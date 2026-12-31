//! Places, blocks, time, weather, explosions, particles.
use super::entities::direction_to;
use crate::run::{C, value_move};
use crate::server;
use crate::text::{from_game, out};
use crate::syntax::{Many, Mode, Table};
use crate::types::*;
use crate::value::{self, ItemValue, Step, Value};
use gourd_plugin::{BlockPos, Location, NameKind, Pos, World, overworld, run_command, spawn_location};
use std::rc::Rc;

fn num(v: Option<&Value>, other: f64) -> f64 {
    v.and_then(Value::num).filter(|n| n.is_finite()).unwrap_or(other)
}
fn world(v: &Value) -> Option<World> {
    match v {
        Value::World(w) => Some(*w),
        v => v.location().map(|l| l.world),
    }
}
/// Blocks for one line at most; more would only end in the time limit.
const MOST: usize = 200_000;
fn block(w: World, p: BlockPos) -> Value {
    Value::Block(w, p, None)
}
fn loot(c: &mut C) -> Vec<gourd_plugin::Item> {
    let tool = c.item(1).map_or_else(gourd_plugin::Item::empty, |i| i.item.clone());
    c.blocks(0).iter().flat_map(|(w, p)| w.block(*p).loot(tool.clone())).collect()
}
fn vectors(c: &mut C, slot: usize) -> Vec<Pos> {
    c.vals(slot).iter().filter_map(|v| if let Value::Vector(v) = v { Some(*v) } else { None }).collect()
}
fn vector(c: &mut C, slot: usize) -> Option<Pos> {
    vectors(c, slot).into_iter().next()
}
fn dot(a: Pos, b: Pos) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// The side of a sign: the front, if nothing else was said.
fn side(c: &C, b: (World, BlockPos)) -> Option<gourd_plugin::Sign> {
    let s = b.0.block(b.1).sign()?;
    Some(if c.tag("back") { s.other_side() } else { s })
}
/// Which line, from 0.
fn line_number(c: &mut C) -> Option<usize> {
    let n = match c.pattern() {
        0 => c.num(0)? as i64,
        _ => (1..=4).find(|n| c.tag(["one", "two", "three", "four"][*n as usize - 1]))?,
    };
    (1..=4).contains(&n).then(|| n as usize - 1)
}
/// The lines someone is just writing on a sign are only known to the event.
fn written(c: &mut C, slot: usize) -> bool {
    if c.run.event.def.source != crate::syntax::Source::SignEdit || c.tag("back") && c.ev("front").is_some() || c.tag("front") && c.ev("front").is_none() {
        return false;
    }
    let same = |b: &Value| if let Value::Block(w, p, _) = b { Some((*w, *p)) } else { None };
    let block = c.ev("block").as_ref().and_then(same);
    c.vals(slot).first().and_then(same).is_none_or(|b| Some(b) == block)
}
fn signs(t: &mut Table) {
    use crate::events::SIGN_LINES;
    t.group("Signs");
    t.expression(
        &["[the] line %number% [of [the] (front:front|back:back) [side]] [of %block%]", "[the] (one:(1st|first)|two:(2nd|second)|three:(3rd|third)|four:(4th|fourth)) line [of [the] (front:front|back:back) [side]] [of %block%]"],
        TEXT,
        Many::One,
        "One line of a sign, 1 to 4. In `on sign change` it is what someone just wrote.",
        "on right click on oak sign:\n    if line 1 of event-block is \"[Heal]\":\n        heal player\n        set line 2 of event-block to \"&2%player%\"",
        |c| {
            let n = line_number(c)?;
            let slot = 1 - c.pattern();
            if written(c, slot) {
                return c.ev(SIGN_LINES[n]).map(|v| v.show());
            }
            let b = c.blocks(slot).first().copied()?;
            side(c, b).map(|s| from_game(&s.line(n)).into())
        },
    )
    .changed(TEXT, |c, mode, new| {
        let Some(n) = line_number(c) else { return };
        let slot = 1 - c.pattern();
        let change = |old: Rc<str>| match mode {
            Mode::Set => new.first().map(|v| v.show()).unwrap_or_default(),
            Mode::Add => format!("{old}{}", new.iter().map(|v| v.show().to_string()).collect::<String>()).into(),
            _ => "".into(),
        };
        if written(c, slot) {
            let old = c.ev(SIGN_LINES[n]).map(|v| v.show()).unwrap_or_default();
            c.run.event.set(SIGN_LINES[n], [Value::Text(change(old))].into_iter().collect());
            return;
        }
        for b in c.blocks(slot) {
            if let Some(s) = side(c, b) {
                s.set_line(n, out(&change(from_game(&s.line(n)).into())));
            }
        }
    });
    t.expression(&["[(all [[of] the]|the)] lines [of [the] (front:front|back:back) [side]] [of %block%]"], TEXT, Many::Many, "All four lines of a sign.", "on right click on oak sign:\n    loop lines of event-block:\n        send \"%loop-value%\"", |c| {
        if written(c, 0) {
            return SIGN_LINES.iter().filter_map(|n| c.ev(n)).map(|v| v.show().to_string()).collect::<Vec<_>>();
        }
        let b = c.blocks(0).first().copied();
        b.and_then(|b| side(c, b)).map(|s| s.lines().iter().map(|l| from_game(l)).collect()).unwrap_or_default()
    })
    .changed(TEXT, |c, mode, new| {
        let lines: Vec<Value> = if mode == Mode::Set { new.iter().take(4).cloned().collect() } else { vec![] };
        if written(c, 0) {
            for (i, n) in SIGN_LINES.into_iter().enumerate() {
                c.run.event.set(n, [lines.get(i).cloned().unwrap_or_else(|| "".into())].into_iter().collect());
            }
            return;
        }
        for b in c.blocks(0) {
            if let Some(s) = side(c, b) {
                s.set_lines(lines.iter().map(|l| out(&l.show())));
            }
        }
    });
    t.effect(&["make [[the] (front|back:back) [side[s]] of] %blocks% have (glowing|off:(normal|non[-| ]glowing)) text"], "Lets the text of signs shine, or not.", "make target block have glowing text", |c| {
        let on = !c.tag("off");
        for b in c.blocks(0) {
            if let Some(s) = side(c, b) {
                s.set_glowing(on);
            }
        }
    });
    t.check(&["[[the] (front|back:back) [side[s]] of] %blocks% {has} glowing text"], "Does the text of a sign shine?", "if target block has glowing text:\n    send \"Bright\"", |v, c| {
        matches!(v, Value::Block(w, p, _) if side(c, (*w, *p)).is_some_and(|s| s.is_glowing()))
    });
    t.effect(&["(wax|off:unwax) %blocks%"], "Nobody can write on a waxed sign.", "wax target block", |c| {
        let on = !c.tag("off");
        for b in c.blocks(0) {
            if let Some(s) = side(c, b) {
                s.set_waxed(on);
            }
        }
    });
    t.property("sign [text] colo[u]r", "blocks", COLOR, "The dye of the text of a sign.", "set sign color of target block to blue", |v, c| {
        let Value::Block(w, p, _) = v else { return None };
        crate::text::color(&side(c, (*w, *p))?.color().replace('_', " ")).map(Value::Color)
    })
    .settable(COLOR, |v, new, c| {
        if let (Value::Block(w, p, _), Some(Value::Color(rgb))) = (v, new) {
            if let Some(s) = side(c, (*w, *p)) {
                s.set_color(&crate::text::color_name(*rgb).replace(' ', "_"));
            }
        }
    });
}

/// A vector turned around another by some degrees.
fn turned(v: Pos, axis: Pos, degrees: f64) -> Pos {
    if dot(axis, axis) == 0.0 {
        return v;
    }
    let k = direction_to(Pos::default(), axis);
    let (s, co) = degrees.to_radians().sin_cos();
    let cross = Pos::new(k.y * v.z - k.z * v.y, k.z * v.x - k.x * v.z, k.x * v.y - k.y * v.x);
    v * co + cross * s + k * (dot(k, v) * (1.0 - co))
}
pub fn rows(t: &mut Table) {
    places(t);
    blocks(t);
    signs(t);
    worlds(t);
    effects(t);
    vector_rows(t);
}

fn places(t: &mut Table) {
    t.group("Places and directions");
    t.expression(
        &[
            "[%-number% [(block|met(er|re))[s]] [to the]] (north east:(north[(-| )]east)|north west:(north[(-| )]west)|south east:(south[(-| )]east)|south west:(south[(-| )]west)|north:north|south:south|east:east|west:west)[ward[s]|ern|erly] [of]",
            "[%-number% [(block|met(er|re))[s]]] (up:(above|over|up[ward[s]])|down:(below|under[neath]|beneath|down[ward[s]]))",
            "[%-number% [(block|met(er|re))[s]]] [flat:horizontal[ly]] (front:(in[ ]front [of]|forward[s])|behind:(behind|backward[s])|left:([to the] left [of])|right:([to the] right [of]))",
            "(at|in|on|to)",
        ],
        DIR,
        Many::One,
        "Where something is, from a place or from where someone looks.",
        "set block 2 blocks above player to stone",
        |c| {
            let n = c.num(0).unwrap_or(1.0);
            let step = match c.pattern() {
                3 => Step::World(0.0, 0.0, 0.0),
                2 => {
                    // walking backwards or sideways stays on the ground
                    let flat = c.tag("horizontal") || !c.tag("front") && !c.tag("behind") || c.tag("flat");
                    if c.tag("front") { Step::Look(n, 0.0, flat) } else if c.tag("behind") { Step::Look(-n, 0.0, flat) } else if c.tag("left") { Step::Look(0.0, -n, true) } else { Step::Look(0.0, n, true) }
                }
                1 => Step::World(0.0, if c.tag("up") { n } else { -n }, 0.0),
                _ => {
                    let (north, south) = (c.call.tags.iter().any(|t| *t == "north"), c.call.tags.iter().any(|t| *t == "south"));
                    let (east, west) = (c.tag("east"), c.tag("west"));
                    let l = if (north || south) && (east || west) { std::f64::consts::FRAC_1_SQRT_2 } else { 1.0 };
                    Step::World(n * l * (east as i32 - west as i32) as f64, 0.0, n * l * (south as i32 - north as i32) as f64)
                }
            };
            Value::Dir(Rc::new([step]))
        },
    );
    t.expression(&["[the] (location|position) of %objects%", "%objects%'[s] (location|position)"], LOC, Many::As(0), "Where someone or something is.", "set {home::%player%} to location of player", |c| c.locations(0));
    t.expression(&["[the] (location|position) %direction% %location%"], LOC, Many::One, "A place next to another.", "teleport player to location 5 above player", |c| c.places(0, 1));
    t.expression(&["[the] (location|position) [at] [\\(][x[ ][=[ ]]]%number%, [y[ ][=[ ]]]%number%, [and] [z[ ][=[ ]]]%number%[\\)] [[(in|of) [[the] world]] %-world/text%]"], LOC, Many::One, "A place by its numbers.", "teleport player to location at 0, 100, 0 in world \"world\"", |c| {
        let pos = Pos::new(c.num(0)?, c.num(1)?, c.num(2)?);
        let w = c.world(3).or_else(|| c.ev_player().map(|p| p.world())).unwrap_or_else(overworld);
        Some(w.at(pos))
    });
    t.expression(&["%locations% offset by %vectors%", "%location%[ ]~[ ]%vectors%"], LOC, Many::As(0), "A place moved by a vector.", "set {_l} to player's location offset by vector(0, 5, 0)", |c| {
        let v = vectors(c, 1).into_iter().fold(Pos::default(), |a, b| a + b);
        c.locations(0).into_iter().map(|l| Location { pos: l.pos + v, ..l }).collect::<Vec<_>>()
    });
    t.expression(&["[the] distance between %location% and %location%", "[the] distance from %location% to %location%"], NUM, Many::One, "How many blocks are between two places.", "if distance between player and {spawn} < 50:\n    cancel event", |c| {
        let (a, b) = (c.location(0)?, c.location(1)?);
        (a.world == b.world).then(|| a.pos.distance(b.pos))
    });
    t.property("(x:x|y:y|z:z)[(-| )](coord[inate]|pos[ition]|loc[ation])[s]", "locations", NUM, "One of the numbers of a place.", "send \"You are at height %player's y-coordinate%\"", |v, c| {
        let p = v.location()?.pos;
        Some(if c.tag("x") { p.x } else if c.tag("y") { p.y } else { p.z })
    })
    .changed(NUM, |c, mode, new| {
        let n = num(new.first(), 0.0);
        let e = c.expr(0);
        for v in e.map(|e| c.run.eval(&e)).unwrap_or_default() {
            let Some(mut l) = v.location() else { continue };
            let place = if c.tag("x") { &mut l.pos.x } else if c.tag("y") { &mut l.pos.y } else { &mut l.pos.z };
            *place = match mode {
                Mode::Set => n,
                Mode::Add => *place + n,
                Mode::Remove | Mode::RemoveAll => *place - n,
                _ => 0.0,
            };
            moved(c, &v, l);
        }
    });
    t.property("(yaw:yaw|pitch)", "locations", NUM, "Where someone looks: yaw left and right, pitch up and down.", "set {_yaw} to player's yaw", |v, c| v.location().map(|l| if c.tag("yaw") { l.yaw } else { l.pitch })).changed(NUM, |c, mode, new| {
        let n = num(new.first(), 0.0) as f32;
        let e = c.expr(0);
        for v in e.map(|e| c.run.eval(&e)).unwrap_or_default() {
            let Some(mut l) = v.location() else { continue };
            let place = if c.tag("yaw") { &mut l.yaw } else { &mut l.pitch };
            *place = match mode {
                Mode::Set => n,
                Mode::Add => *place + n,
                Mode::Remove | Mode::RemoveAll => *place - n,
                _ => 0.0,
            };
            moved(c, &v, l);
        }
    });
    t.expression(&["[the] (middle|center) [point] of %locations%", "%locations%'[s] (middle|center)"], LOC, Many::As(0), "The middle of the block a place is in.", "teleport player to center of {_block}", |c| {
        c.locations(0).into_iter().map(|l| Location { pos: l.pos.block().into(), ..l }).collect::<Vec<_>>()
    });
    t.expression(&["[the] mid[-]point (of|between) %location% and %location%"], LOC, Many::One, "The place in the middle of two others.", "set {_m} to midpoint between {a} and {b}", |c| {
        let (a, b) = (c.location(0)?, c.location(1)?);
        (a.world == b.world).then(|| Location { pos: (a.pos + b.pos) * 0.5, ..a })
    });
    t.expression(&["%locations% with yaw %-number% [and pitch %-number%]", "%locations% with pitch %-number%"], LOC, Many::As(0), "The same place, looking somewhere else.", "teleport player to player's location with yaw 0 and pitch 0", |c| {
        let (yaw, pitch) = if c.pattern() == 1 { (None, c.num(1)) } else { (c.num(1), c.num(2)) };
        let all = c.locations(0).into_iter();
        all.map(|l| Value::Loc(Location { yaw: yaw.map_or(l.yaw, |n| n as f32), pitch: pitch.map_or(l.pitch, |n| n as f32), ..l })).collect::<Vec<_>>()
    });
    t.property("(altitude|height)", "locations", NUM, "How high a place is.", "send player's altitude", |v, _| v.location().map(|l| l.pos.y));
    t.property("[horizontal] facing", "entities", TEXT, "The direction someone looks: north, east, south or west.", "send player's facing", |v, _| {
        let yaw = v.location()?.yaw.rem_euclid(360.0);
        Some(["south", "west", "north", "east"][(yaw / 90.0).round() as usize % 4])
    });
    t.check(&["%locations% {is} within %location% and %location%", "%locations% {is} between %location% and %location%"], "Is a place inside a box with these corners?", "if player is within {arena::1} and {arena::2}:\n    send \"In the arena\"", |v, c| {
        let (Some(l), Some(a), Some(b)) = (v.location(), c.location(1), c.location(2)) else { return false };
        l.world == a.world && a.world == b.world && l.pos.block().is_between(a.pos.block(), b.pos.block())
    });
    t.check(&["%locations/entities% {is} (in|within|inside [of]) %worlds%"], "Is someone in one of these worlds?", "if player is in world \"world_nether\":\n    send \"Hot here\"", |v, c| {
        v.location().is_some_and(|l| c.vals(1).iter().any(|w| matches!(w, Value::World(w) if *w == l.world)))
    });
    t.check(&["%locations% {is} within %number% (block|metre|meter)[s] (around|of) %locations%", "%locations% {is} (within|in) radius %number% (around|of) %locations%"], "Is it near?", "if player is within 5 blocks of {spawn}:\n    send \"At spawn\"", |v, c| {
        let (Some(l), Some(r)) = (v.location(), c.num(1)) else { return false };
        c.locations(2).iter().any(|x| x.world == l.world && x.pos.distance(l.pos) <= r)
    });
}
/// A place in a variable changes there, someone who stands there moves.
fn moved(c: &mut C, v: &Value, l: Location) {
    match v.entity() {
        Some(e) => e.teleport(l),
        None => {
            if let Some(e) = c.expr(0) {
                c.run.change_to(Mode::Set, &e, [Value::Loc(l)].into_iter().collect(), true);
            }
        }
    }
}

fn blocks(t: &mut Table) {
    t.expression(&["[(all [[of] the]|the)] drops of %blocks% [(using|with) %-item%]", "%blocks%'[s] drops [(using|with) %-item%]"], ITEM, Many::Many, "What a block would drop, with a tool or the bare hand.", "give player drops of target block using diamond pickaxe", loot);
    t.group("Blocks");
    t.expression(&["[(all [[of] the]|the)] blocks (up:above|down:(below|under)) %location%"], BLOCK, Many::Many, "All blocks up to the sky or down to the bottom of the world.", "loop blocks above player:\n    if loop-block is not air:\n        send \"There is a roof\"\n        stop loop", |c| {
        let Some(l) = c.location(0) else { return vec![] };
        let (at, step) = (l.pos.block(), if c.tag("down") { -1 } else { 1 });
        (1..400).map(|i| at.offset(0, i * step, 0)).take_while(|b| (-64..320).contains(&b.y)).map(|b| block(l.world, b)).collect()
    });
    t.expression(&["[the] block[s] (at|of|in) %locations%", "[the] block[s] %direction% %locations%", "%locations%'[s] block"], BLOCK, Many::As(0), "The block at a place or next to it.", "set block below player to gold block", |c| {
        let l = if c.pattern() == 1 { c.places(0, 1) } else { c.locations(0) };
        l.into_iter().map(|l| block(l.world, l.pos.block())).collect::<Vec<_>>()
    });
    t.expression(&["[the] [actual[ly]|exact] target[ed] block[s] [of %players%]", "%players%'[s] [actual[ly]|exact] target[ed] block[s]"], BLOCK, Many::As(0), "The block someone looks at, up to 100 blocks away.", "set player's target block to glass", |c| c.players(0).into_iter().filter_map(|p| p.target_block(100.0)).collect::<Vec<_>>());
    t.expression(
        &["[(all [[of] the]|the)] blocks (in|within) radius %number% [(of|around) %location%]", "[(all [[of] the]|the)] blocks around %location% in radius %number%", "[(all [[of] the]|the)] blocks within %number% (block|met(er|re))[s] (of|around) %location%"],
        BLOCK,
        Many::Many,
        "All blocks in a ball.",
        "loop blocks in radius 3 around player:\n    if loop-block is dirt:\n        set loop-block to grass block",
        |c| {
            let (r, l) = if c.pattern() == 1 { (1, 0) } else { (0, 1) };
            let (Some(r), Some(l)) = (c.num(r), c.location(l)) else { return vec![] };
            let (r, m) = (r.clamp(0.0, 40.0), l.pos.block());
            let n = r.floor() as i32;
            let mut out = vec![];
            for y in -n..=n {
                for x in -n..=n {
                    for z in -n..=n {
                        if f64::from(x * x + y * y + z * z) <= r * r {
                            out.push(block(l.world, BlockPos::new(m.x + x, m.y + y, m.z + z)));
                        }
                    }
                }
            }
            crate::run::work(out.len() as u32 / 8);
            out
        },
    );
    t.expression(&["[(all [[of] the]|the)] blocks (within|(from|between)) %location% (to|and) %location%"], BLOCK, Many::Many, "All blocks in a box with these corners.", "set blocks between {a} and {b} to air", |c| {
        let (Some(a), Some(b)) = (c.location(0), c.location(1)) else { return vec![] };
        if a.world != b.world {
            return vec![];
        }
        let (p, q) = (a.pos.block(), b.pos.block());
        let mut out = vec![];
        for y in p.y.min(q.y)..=p.y.max(q.y) {
            for x in p.x.min(q.x)..=p.x.max(q.x) {
                for z in p.z.min(q.z)..=p.z.max(q.z) {
                    if out.len() >= MOST {
                        server::unknown("box that is small enough: only the first 200000 blocks are used, not all of", "it");
                        return out;
                    }
                    out.push(block(a.world, BlockPos::new(x, y, z)));
                }
            }
        }
        out
    });
    t.expression(&["[(all [[of] the]|the)] blocks %direction% %location% (to|until) %number%"], BLOCK, Many::Many, "A row of blocks in a direction.", "loop blocks above player until 5:\n    set loop-block to ladder", |c| {
        let (Some(Value::Dir(d)), Some(l), Some(n)) = (c.one(0), c.location(1), c.int(2)) else { return vec![] };
        let mut at = l;
        (0..n.clamp(0, 500))
            .map(|_| {
                at = value_move(at, &d);
                block(at.world, at.pos.block())
            })
            .collect()
    });
    t.effect(&["set [all] [the] blocks (within|(from|between)) %location% (to|and) %location% to %item%"], "Fills a box quickly, also a big one.", "set all blocks between {a} and {b} to stone", |c| {
        let (a, b, i) = (c.location(0)?, c.location(1)?, c.item(2)?);
        if a.world != b.world {
            return None;
        }
        let name = i.kinds[0].split('[').next().unwrap_or("").to_owned();
        if name == "air" || crate::names::exists(NameKind::Block, &name) {
            a.world.fill(a.pos.block(), b.pos.block(), &*i.kinds[0]);
        }
        Some(())
    });
    t.effect(&["replace [all] [the] %items% (within|(from|between)) %location% (to|and) %location% with %item%"], "Changes only some blocks in a box.", "replace all stone between {a} and {b} with gold ore", |c| {
        let (a, b, to) = (c.location(1)?, c.location(2)?, c.item(3)?);
        let is_block = |n: &str| n == "air" || crate::names::exists(NameKind::Block, n);
        if a.world != b.world || !is_block(to.kinds[0].split('[').next().unwrap_or("")) {
            return None;
        }
        for i in c.items(0) {
            for k in i.kinds.iter().filter(|k| is_block(k.split('[').next().unwrap_or(""))) {
                a.world.replace(a.pos.block(), b.pos.block(), k, &*to.kinds[0]);
            }
        }
        Some(())
    });
    t.effect(&["break %blocks% [naturally] [using %-item%]"], "Breaks blocks, they drop their items.", "break player's target block", |c| c.blocks(0).into_iter().for_each(|(w, p)| w.break_block(p, true)));
    t.expression(&["[the] block (data|state) of %blocks%", "%blocks%'[s] block (data|state)"], ITEM, Many::As(0), "The kind of a block with all details.", "set {_b} to block data of target block", |c| {
        c.blocks(0).into_iter().map(|(w, p)| ItemValue { kinds: Rc::new([w.block(p).full_name().into()]), item: value::raw_item(w.block(p).name(), 1) }).collect::<Vec<_>>()
    });
    t.expression(&["[the] block (state|property) %text% of %blocks%"], TEXT, Many::As(1), "One detail of a block, such as `facing` or `open`.", "if block property \"open\" of target block is \"true\":\n    send \"It is open\"", |c| {
        let n = c.text(0).unwrap_or_else(|| "".into());
        c.blocks(1).into_iter().filter_map(|(w, p)| w.block(p).property(&n)).collect::<Vec<_>>()
    });
    t.expression(&["[the] light[ ]level [(of|at) %location%]"], NUM, Many::One, "How bright it is, from 0 to 15.", "if light level at player < 8:\n    send \"Dark here\"", |c| c.location(0).map(|l| l.world.light(l.pos.block())).map(|(a, b)| a.max(b)));
    t.expression(&["[the] biome (of|at) %locations%", "%locations%'[s] biome"], BIOME, Many::As(0), "The biome at a place.", "send \"You are in a %biome of player%\"", |c| {
        c.locations(0).into_iter().map(|l| Value::Word(BIOME, l.world.biome(l.pos.block()).trim_start_matches("minecraft:").replace('_', " ").as_str().into())).collect::<Vec<_>>()
    });
    t.expression(&["[the] highest [solid] block (at|of) %locations%", "%locations%'[s] highest [solid] block"], BLOCK, Many::As(0), "The top block at a place.", "teleport player to location above highest block at player", |c| {
        c.locations(0).into_iter().map(|l| (l, l.pos.block())).map(|(l, p)| block(l.world, BlockPos::new(p.x, l.world.surface(p.x, p.z) - 1, p.z))).collect::<Vec<_>>()
    });
    t.check(&["%blocks% {is} [a] solid [block]"], "Can one stand on it?", "if block below player is solid:\n    send \"Safe\"", |v, _| {
        // Gourd has no list of solid blocks; these are the ones people walk through
        v.item().is_some_and(|i| {
            let n = i.id().to_owned();
            !["air", "cave_air", "void_air", "water", "lava", "fire", "soul_fire", "snow", "vine", "light", "tripwire", "cobweb"].contains(&&*n)
                && !["_torch", "_sapling", "_flower", "_tulip", "grass", "fern", "_carpet", "_sign", "_banner", "_button", "_pressure_plate", "rail", "_wire", "_portal"].iter().any(|e| n.ends_with(e))
        })
    });
}

fn worlds(t: &mut Table) {
    t.group("Worlds, time and weather");
    t.expression(&["[the] world [(named|with name)] %text%"], WORLD, Many::One, "A world by its name: world, world_nether or world_the_end.", "teleport player to spawn of world \"world\"", |c| c.text(0).and_then(|n| value::world(&n)));
    t.expression(&["[the] world[s] of %locations/entities%", "%locations/entities%'[s] world[s]"], WORLD, Many::As(0), "The world someone is in.", "if player's world is world \"world_nether\":\n    send \"Hot\"", |c| {
        let e = c.expr(0);
        e.map(|e| c.run.eval(&e)).unwrap_or_default().iter().filter_map(world).collect::<Vec<_>>()
    });
    t.expression(&["[(all [[of] the]|the)] worlds"], WORLD, Many::Many, "All worlds.", "loop all worlds:\n    send \"%loop-world%\"", |_| vec![overworld(), gourd_plugin::nether(), gourd_plugin::the_end()]);
    t.expression(&["[the] spawn[s] [(point|location)[s]] [of %-worlds%]", "%worlds%'[s] spawn[s] [(point|location)[s]]"], LOC, Many::One, "Where new players start. It can be set, only in the world `world`.", "teleport player to spawn", |c| match c.world(0) {
        // the other worlds have no spawn of their own
        Some(w) if w != overworld() => w.at(Pos::new(0.5, 100.0, 0.5)),
        _ => spawn_location(),
    })
    .changed(LOC, |_, mode, new| {
        if let (Mode::Set, Some(l)) = (mode, new.first().and_then(Value::location)) {
            if l.world == overworld() {
                let p = l.pos.block();
                run_command(format!("setworldspawn {} {} {} {:.1} {:.1}", p.x, p.y, p.z, l.yaw.rem_euclid(360.0), l.pitch));
            } else {
                crate::run::complain("only the world \"world\" has a spawn".into());
            }
        }
    });
    t.expression(&["[the] time[s] [([with]in|of) %-worlds/entities%]", "%worlds/entities%'[s] time[s]"], TIME, Many::One, "The time of day in the game.", "set time in world \"world\" to 7:00", |_| Value::Time((gourd_plugin::time_of_day() % 24000) as i32)).changed(TIME | SPAN | NUM, |_, mode, new| {
        let now = gourd_plugin::time_of_day();
        let to = |t: i64| {
            let day = now / 24000 * 24000;
            gourd_plugin::set_time_of_day(day + t.rem_euclid(24000) as u64);
        };
        match (mode, new.first()) {
            (Mode::Set, Some(Value::Time(t))) => to(i64::from(*t)),
            (Mode::Set, Some(Value::Num(n))) => to(*n as i64),
            (Mode::Add, Some(Value::Span(s))) => gourd_plugin::set_time_of_day(now + (*s / 50) as u64),
            (Mode::Remove, Some(Value::Span(s))) => gourd_plugin::set_time_of_day(now.saturating_sub((*s / 50) as u64)),
            _ => {}
        }
    });
    t.effect(&["set [the] time (in|of) %worlds% to (day|noon:noon|night:night|midnight:midnight)", "make it (day|noon:noon|night:night|midnight:midnight) [in %-worlds%]"], "Changes the time of day.", "make it day", |c| {
        let t = if c.tag("noon") { 6000 } else if c.tag("night") { 13000 } else if c.tag("midnight") { 18000 } else { 1000 };
        gourd_plugin::set_time_of_day(gourd_plugin::time_of_day() / 24000 * 24000 + t);
    });
    t.condition(&["(it|%-worlds%) {is} [currently] (day|night:night)[time]", "[the] time {is} (day|night:night)"], "Is it day or night?", "if it is night:\n    send \"Good night\"", |c| {
        ((gourd_plugin::time_of_day() % 24000) >= 12300) == c.tag("night")
    });
    t.expression(&["[the] weather [(in|of) %-worlds/entities%]", "%worlds/entities%'[s] weather"], WEATHER, Many::One, "Clear, rain or thunder.", "set weather to rain", |_| Value::Word(WEATHER, server::weather())).changed(WEATHER, |_, mode, new| {
        let w = if mode == Mode::Set { new.first().map(Value::show) } else { None };
        server::set_weather(w.as_deref().unwrap_or("clear"));
    });
    t.effect(&["make it (clear:(sunny|clear)|rain:(rain|rainy)|thunder:(thunder|stormy)) [in %-worlds%]"], "Changes the weather.", "make it rain", |c| server::set_weather(if c.tag("rain") { "rain" } else if c.tag("thunder") { "thunder" } else { "clear" }));
    t.condition(&["it {is} (raining|thunder:thundering)"], "How is the weather?", "if it is raining:\n    send \"Take an umbrella\"", |c| {
        let w = server::weather();
        if c.tag("thunder") { &*w == "thunder" } else { &*w != "clear" }
    });
    t.effect(&["set [the] difficult(y|ies) (of|in) %worlds% to (peaceful:peaceful|easy:easy|normal:normal|hard:hard)", "set %worlds%'[s] difficult(y|ies) to (peaceful:peaceful|easy:easy|normal:normal|hard:hard)"], "Changes how hard the game is, in all worlds.", "set difficulty of world \"world\" to hard", |c| {
        let d = ["peaceful", "easy", "normal", "hard"].into_iter().find(|d| c.tag(d)).unwrap_or("normal");
        run_command(format!("difficulty {d}"));
    });
    t.effect(&["set [the] gamerule %text% (of|in) %worlds% to %number/boolean/text%", "set [the] gamerule %text% to %number/boolean/text%", "set [the] gamerule <.+> (of|in) %worlds% to %number/boolean/text%", "set [the] gamerule <.+> to %number/boolean/text%"], "Changes a rule of the game.", "set gamerule \"keep_inventory\" to true", |c| {
        let v = c.one([2, 1, 1, 0][c.pattern()])?.show();
        let rule = if c.pattern() < 2 { c.text(0)? } else { c.call.texts.first()?.clone() };
        // keepInventory is keep_inventory now
        let mut name = String::new();
        for ch in rule.chars().filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_') {
            if ch.is_ascii_uppercase() {
                name.push('_');
            }
            name.push(ch.to_ascii_lowercase());
        }
        run_command(format!("gamerule {name} {}", v.split_whitespace().next()?));
        Some(())
    });
    t.effect(&["save [[the] world[s]] [%-worlds%]"], "Writes the worlds to the disk.", "save worlds", |_| run_command("save-all"));
    t.expression(&["[the] (environment|dimension) of %worlds%", "%worlds%'[s] (environment|dimension)"], ENVIRONMENT, Many::As(0), "What kind of world it is: normal, nether or the end.", "if environment of player's world is nether:\n    send \"Hot\"", |c| {
        let name = |w: World| match w {
            w if w == gourd_plugin::nether() => "nether",
            w if w == gourd_plugin::the_end() => "the end",
            _ => "normal",
        };
        c.vals(0).iter().filter_map(|v| if let Value::World(w) = v { Some(Value::Word(ENVIRONMENT, name(*w).into())) } else { None }).collect::<Vec<_>>()
    });
    t.expression(&["[the] sea level (of|in) %worlds%", "%worlds%'[s] sea level"], NUM, Many::As(0), "How high the water stands.", "send sea level in player's world", |c| {
        c.vals(0).iter().filter_map(|v| if let Value::World(w) = v { Some(if *w == overworld() { 63.0 } else if *w == gourd_plugin::nether() { 32.0 } else { 0.0 }) } else { None }).collect::<Vec<_>>()
    });
    t.check(&["[the] script[s] [%-texts%] {is} loaded"], "Is a script on?", "if script \"shop\" is loaded:\n    send \"Type /shop\"", |v, _| {
        let name = v.show().to_lowercase();
        crate::script::scripts().iter().any(|s| s.name.to_lowercase().trim_end_matches(".sk") == name.trim_end_matches(".sk"))
    });
    t.expression(&["[(all [[of] the]|the)] [(loaded|enabled)] scripts"], TEXT, Many::Many, "The names of all scripts that are on.", "send \"%scripts%\"", |_| crate::script::scripts().iter().map(|s| s.name.clone()).collect::<Vec<_>>());
    t.effect(&["(reload|enable:(enable|load)|disable:(disable|unload)) [the] s(k|c)ript[s] [file[s]] [named] %texts%"], "The same as the command /skript.", "reload script \"shop\"", |c| {
        let what = if c.tag("enable") { "enable" } else if c.tag("disable") { "disable" } else { "reload" };
        // a name can't bring in another command
        let fine = |n: &&Rc<str>| !n.is_empty() && !n.chars().any(char::is_control);
        c.texts(0).iter().filter(fine).for_each(|n| run_command(format!("skript {what} {n}")));
    });
    t.effect(&["(stop|shut[ ]down) [the] server"], "Stops the server.", "stop the server", |_| run_command("stop"));
    t.expression(&["[the] (tps|ticks per second)"], NUM, Many::One, "How many ticks the server makes in a second; 20 is good.", "send \"TPS: %tps%\"", |_| server::tps());
    t.expression(&["[the] [server] (mspt|(milliseconds|ms) per tick)"], NUM, Many::One, "How many milliseconds of work a tick needs, on average over the last 10 seconds. Up to 50 the server makes 20 ticks per second.", "send \"MSPT: %mspt%\"", |_| (server::performance().mspt * 100.0).round() / 100.0);
    t.expression(&["[the] [server] [used] (ram|memory) [usage]"], NUM, Many::One, "How many megabytes of memory the server uses, with all plugins.", "send \"RAM: %ram% MB\"", |_| megabytes(server::performance().memory));
    t.expression(&["[the] [server] free (ram|memory)"], NUM, Many::One, "How many megabytes of memory of the computer are free.", "send \"%free ram% MB are free\"", |_| megabytes(server::performance().free_memory));
    t.expression(&["[the] [server] (total|max[imum]) (ram|memory)"], NUM, Many::One, "How many megabytes of memory the computer has. Gourd has no limit of its own, other than servers in Java.", "send \"%ram% of %total ram% MB\"", |_| megabytes(server::performance().total_memory));
    t.expression(&["[the] minecraft[( |-)]version"], TEXT, Many::One, "The version of the game.", "send minecraft version", |_| server::VERSION);
    t.expression(&["[the] skript[( |-)]version"], TEXT, Many::One, "The version of this plugin.", "send skript version", |_| env!("CARGO_PKG_VERSION"));
    t.expression(&["[the] [current] script['s] [name]"], TEXT, Many::One, "The name of this file.", "send script name", |c| c.run.script_name());
}

fn megabytes(bytes: u64) -> f64 {
    (bytes >> 20) as f64
}

fn effects(t: &mut Table) {
    t.group("Explosions, lightning and particles");
    t.effect(&["(strike|create) lightning effect:([ ]effect) [%-direction% %locations%]", "(strike|create) lightning [%-direction% %locations%]"], "Lets lightning strike. With `effect` it hurts nobody.", "strike lightning at target block", |c| {
        let harmless = c.tag("effect");
        for l in c.places(0, 1) {
            if harmless {
                l.world.sound(l.pos, "entity.lightning_bolt.thunder");
                l.world.particles(l.pos, gourd_plugin::particles("electric_spark").count(60).spread(1.5));
            } else {
                l.world.lightning(l.pos);
            }
        }
    });
    t.effect(
        &["[(create|make)] [a[n]] [safe:safe] explosion (of|with) (force|strength|power) %number% [%-direction% %locations%] [fire:with fire]", "[(create|make)] [a] fake explosion [effect] [%-number%] [%-direction% %locations%]"],
        "Makes something explode. A safe explosion only looks and hurts nobody; 4 is like TNT.",
        "create a safe explosion with force 4 at player",
        |c| {
            let fake = c.pattern() == 1 || c.tag("safe");
            let power = c.num(0).unwrap_or(4.0).clamp(0.0, 50.0) as f32;
            for l in c.places(1, 2) {
                if fake {
                    l.world.sound(l.pos, gourd_plugin::sound("entity.generic.explode").volume(4.0));
                    l.world.particles(l.pos, gourd_plugin::particles("explosion").count(8).spread(f64::from(power) / 3.0));
                } else {
                    l.world.explode(l.pos, power);
                }
            }
        },
    );
    t.effect(&["(launch|spawn|create) [a] firework [[with] colo[u]r[ed] %-colors%] [%-direction% %locations%]", "(launch|spawn|create) [a] [%-colors%] firework [%-direction% %locations%]", "(launch|spawn|create) [a] (star:star|creeper:creeper|large:(large|big) ball|burst:burst)[(-| )shaped] firework [[with] colo[u]r[ed] %-colors%] [%-direction% %locations%]"], "A firework that explodes at once, as a ball, large ball, star, creeper or burst.", "launch firework coloured red and blue above player", |c| {
        let mut colors: Vec<u32> = c.vals(0).iter().filter_map(|v| if let Value::Color(c) = v { Some(*c) } else { None }).collect();
        if colors.is_empty() {
            colors.push(0xFFAA00);
        }
        let shape = [("star", "star"), ("creeper", "creeper"), ("large", "large_ball"), ("burst", "burst")].into_iter().find(|s| c.tag(s.0)).map_or("ball", |s| s.1);
        c.places(1, 2).into_iter().for_each(|l| l.world.firework(l.pos, shape, &colors));
    });
    t.effect(
        &[
            "(play|show|draw|spawn) %number% [of] %particles% [particle[s]] [%-direction% %locations%] [(to|for) %-players%]",
            "(play|show|draw|spawn) %particles% [particle[s]] [%-direction% %locations%] [(to|for) %-players%]",
            "(play|show|draw|spawn) %number% [of] %particles% [particle[s]] [%-direction% %locations%] (offset by|with offset) %vector% [(at|with) speed %-number%]",
        ],
        "Shows particles, to everyone near or only to some players.",
        "draw 20 heart particles above player",
        |c| {
            let (n, what, d, to) = if c.pattern() == 1 { (1.0, 0, 1, c.players(3)) } else { (c.num(0).unwrap_or(1.0), 1, 2, if c.pattern() == 0 { c.players(4) } else { vec![] }) };
            let some = c.has(if c.pattern() == 1 { 3 } else { 4 }) && c.pattern() != 2;
            let (spread, speed) = if c.pattern() == 2 { (vector(c, 4).map_or(0.0, |v| v.x.abs().max(v.y.abs()).max(v.z.abs())), c.num(5).unwrap_or(0.0)) } else { (0.3, 0.0) };
            for p in c.vals(what) {
                let p = gourd_plugin::particles(p.show().to_string()).count(n.clamp(0.0, 10_000.0) as i32).spread(spread).speed(speed as f32);
                for l in c.places(d, d + 1) {
                    if some { to.iter().for_each(|x| x.particles(l.pos, p.clone())) } else { l.world.particles(l.pos, p.clone()) }
                }
            }
        },
    );
    t.effect(&["(play|show|draw|spawn) [%-number% [of]] %color% dust [particle[s]] [%-direction% %locations%]"], "Shows coloured dust.", "draw 10 of red dust at player", |c| {
        let n = c.num(0).unwrap_or(1.0).clamp(0.0, 10_000.0) as i32;
        let Some(Value::Color(rgb)) = c.one(1) else { return };
        for l in c.places(2, 3) {
            l.world.particles(l.pos, gourd_plugin::particles("dust").count(n).color(rgb).spread(0.3));
        }
    });
}

fn vector_rows(t: &mut Table) {
    t.group("Vectors");
    t.expression(&["[a] [new] vector [(from|at|to)] %number%,[ ]%number%(,[ ]| and )%number%"], VECTOR, Many::One, "Three numbers for a direction with a length.", "set {_v} to vector 0, 1, 0", |c| Some(Pos::new(c.num(0)?, c.num(1)?, c.num(2)?)));
    t.expression(&["[the] vector (from|between) %location% (to|and) %location%"], VECTOR, Many::One, "The way from one place to another.", "set {_v} to vector from player to {target}", |c| Some(c.location(1)?.pos - c.location(0)?.pos));
    t.expression(&["[a] [new] vector (from|with) yaw %number% and pitch %number%"], VECTOR, Many::One, "A direction of length 1.", "set {_v} to vector from yaw 90 and pitch 0", |c| {
        Some(Location { world: overworld(), pos: Pos::default(), yaw: c.num(0)? as f32, pitch: c.num(1)? as f32 }.direction())
    });
    t.expression(&["[the] vector of %locations%", "[the] (look|view) direction of %locations%"], VECTOR, Many::As(0), "A place as a vector, or where someone looks.", "push player in direction look direction of player with speed 2", |c| {
        c.locations(0).into_iter().map(|l| if c.pattern() == 0 { l.pos } else { l.direction() }).collect::<Vec<_>>()
    });
    t.effect(&["push %entities% (in direction|along) %vector% [(at|with) (speed|force) %-number%]"], "Pushes along a vector.", "push player along vector(0, 1, 0) with speed 2", |c| {
        let v = vector(c, 1)?;
        let v = c.num(2).map_or(v, |s| direction_to(Pos::default(), v) * s);
        c.entities(0).iter().for_each(|e| e.set_velocity(e.velocity() + v));
        Some(())
    });
    t.expression(&["normali(z|s)ed %vectors%", "%vectors% normali(z|s)ed"], VECTOR, Many::As(0), "The same direction with length 1.", "set {_v} to normalized {_v}", |c| vectors(c, 0).into_iter().map(|v| direction_to(Pos::default(), v)).collect::<Vec<_>>());
    t.expression(&["[the] (vector|standard) length[s] of %vectors%", "%vectors%'[s] (vector|standard) length[s]"], NUM, Many::As(0), "How long a vector is.", "send vector length of {_v}", |c| vectors(c, 0).into_iter().map(|v| v.length()).collect::<Vec<_>>());
    t.expression(&["%vector% dot %vector%"], NUM, Many::One, "Dot product.", "set {_d} to {_a} dot {_b}", |c| Some(dot(vector(c, 0)?, vector(c, 1)?)));
    t.expression(&["%vector% cross %vector%"], VECTOR, Many::One, "Cross product.", "set {_c} to {_a} cross {_b}", |c| {
        let (a, b) = (vector(c, 0)?, vector(c, 1)?);
        Some(Pos::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x))
    });
    t.expression(&["[the] angle between %vector% and %vector%"], NUM, Many::One, "The angle in degrees.", "send angle between {_a} and {_b}", |c| {
        let (a, b) = (vector(c, 0)?, vector(c, 1)?);
        Some((dot(a, b) / (a.length() * b.length())).clamp(-1.0, 1.0).acos().to_degrees())
    });
    t.expression(&["[the] (x:x|y:y|z:z) [component] of %vectors%", "%vectors%'[s] (x:x|y:y|z:z) [component]"], NUM, Many::As(0), "One number of a vector. It can be changed if the vector is in a variable.", "set {_v} to vector(1, 2, 3)\nset y of {_v} to 5", |c| vectors(c, 0).into_iter().map(|v| if c.tag("x") { v.x } else if c.tag("y") { v.y } else { v.z }).collect::<Vec<_>>())
    .changed(NUM, |c, mode, new| {
        let n = num(new.first(), 0.0);
        let (x, y) = (c.tag("x"), c.tag("y"));
        let Some(e) = c.expr(0) else { return };
        // a place in a variable has the same numbers
        let change = |mut v: Value| {
            let p = match &mut v {
                Value::Vector(p) => p,
                Value::Loc(l) => &mut l.pos,
                _ => return v,
            };
            let place = if x { &mut p.x } else if y { &mut p.y } else { &mut p.z };
            *place = match mode {
                Mode::Set => n,
                Mode::Add => *place + n,
                Mode::Remove | Mode::RemoveAll => *place - n,
                _ => 0.0,
            };
            v
        };
        let new: crate::value::Vals = c.run.eval(&e).into_iter().map(change).collect();
        if !new.is_empty() {
            c.run.change_to(Mode::Set, &e, new, true);
        }
    });
    t.expression(&["[the] squared length[s] of %vectors%", "%vectors%'[s] squared length[s]"], NUM, Many::As(0), "The length multiplied with itself.", "send squared length of {_v}", |c| vectors(c, 0).into_iter().map(|v| dot(v, v)).collect::<Vec<_>>());
    t.expression(&["[a] [new] (round:cylindrical|spherical) vector [(from|with)] [radius] %number%, [yaw] %number%(,[ and]| and) [(height|pitch)] %number%"], VECTOR, Many::One, "A vector from a distance and one or two angles.", "loop integers from 0 to 35:\n    set {_v} to cylindrical vector radius 2, yaw loop-value * 10, height 1", |c| {
        let (r, yaw, last) = (c.num(0)?, c.num(1)?, c.num(2)?);
        if c.tag("round") {
            let (s, co) = yaw.to_radians().sin_cos();
            return Some(Pos::new(r * co, last, r * s));
        }
        Some(Location { world: overworld(), pos: Pos::default(), yaw: yaw as f32, pitch: last as f32 }.direction() * r)
    });
    t.expression(&["[the] vect[or] projection [of] %vector% on[to] %vector%"], VECTOR, Many::One, "The part of a vector that goes the way of another.", "set {_p} to vector projection of {_a} onto {_b}", |c| {
        let (a, b) = (vector(c, 0)?, vector(c, 1)?);
        let l = dot(b, b);
        Some(if l == 0.0 { Pos::default() } else { b * (dot(a, b) / l) })
    });
    t.expression(&["%vector% to location in %world% [with yaw %-number% and pitch %-number%]", "location (from|of) %vector% in %world% [with yaw %-number% and pitch %-number%]"], LOC, Many::One, "The place that a vector means.", "teleport player to location of {_v} in player's world", |c| {
        let Some(Value::World(world)) = c.one(1) else { return None };
        Some(Value::Loc(Location { world, pos: vector(c, 0)?, yaw: c.num(2).unwrap_or(0.0) as f32, pitch: c.num(3).unwrap_or(0.0) as f32 }))
    });
    t.effect(&["rotate %vectors% around %vector% by %number% [degrees]"], "Turns vectors in variables.", "rotate {_v} around vector(0, 1, 0) by 45", |c| {
        let (axis, n) = (vector(c, 1)?, c.num(2)?);
        let new = vectors(c, 0).into_iter().map(|v| Value::Vector(turned(v, axis, n))).collect();
        let e = c.expr(0)?;
        c.run.change_to(Mode::Set, &e, new, true);
        Some(())
    });
    t.expression(&["%vectors% rotated around %vector% by %number% [degrees]"], VECTOR, Many::As(0), "A vector turned around another.", "set {_v} to {_v} rotated around vector(1, 1, 1) by 45", |c| {
        let (Some(axis), Some(n)) = (vector(c, 1), c.num(2)) else { return vec![] };
        vectors(c, 0).into_iter().map(|v| turned(v, axis, n)).collect()
    });
    t.expression(&["[a] random vector"], VECTOR, Many::One, "A direction by chance.", "push player along random vector", |_| {
        let r = || crate::host::random_f64() * 2.0 - 1.0;
        direction_to(Pos::default(), Pos::new(r(), r(), r()))
    });
    t.expression(&["%vectors% rotated around [the] (x:x|y:y|z:z)(-| )axis by %number% [degrees]"], VECTOR, Many::As(0), "A turned vector.", "set {_v} to {_v} rotated around y-axis by 90", |c| {
        let (s, co) = c.num(1).unwrap_or(0.0).to_radians().sin_cos();
        let (x, y) = (c.tag("x"), c.tag("y"));
        let turn = |v: Pos| {
            if x {
                Pos::new(v.x, v.y * co - v.z * s, v.y * s + v.z * co)
            } else if y {
                Pos::new(v.x * co + v.z * s, v.y, v.z * co - v.x * s)
            } else {
                Pos::new(v.x * co - v.y * s, v.x * s + v.y * co, v.z)
            }
        };
        vectors(c, 0).into_iter().map(turn).collect::<Vec<_>>()
    });
}
