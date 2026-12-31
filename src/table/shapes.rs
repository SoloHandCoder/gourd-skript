//! Shapes: points of circles and lines, for particles and for building, and blocks that belong together.
use crate::run::{C, complain, work};
use crate::syntax::{Many, Table};
use crate::types::*;
use crate::value::Value;
use gourd_plugin::{BlockPos, Location, NameKind, Pos, World, overworld, particles, run_command};
use std::collections::{HashSet, VecDeque};
use std::f64::consts::{PI, TAU};

/// More would only make the server slow.
const MOST_POINTS: f64 = 10_000.0;
const MOST_BLOCKS: usize = 200_000;

fn ring(l: Location, r: f64, n: usize) -> Vec<Location> {
    (0..n).map(|i| (i as f64 / n as f64 * TAU).sin_cos()).map(|(s, c)| Location { pos: l.pos + Pos::new(c * r, 0.0, s * r), ..l }).collect()
}
/// Points all over a ball, everywhere about as far from each other.
fn ball(l: Location, r: f64, n: usize) -> Vec<Location> {
    let turn = PI * (3.0 - 5f64.sqrt());
    (0..n)
        .map(|i| {
            let y = 1.0 - (i as f64 + 0.5) / n as f64 * 2.0;
            let (s, c) = (turn * i as f64).sin_cos();
            let flat = (1.0 - y * y).sqrt();
            Location { pos: l.pos + Pos::new(c * flat, y, s * flat) * r, ..l }
        })
        .collect()
}
fn spiral(l: Location, r: f64, height: f64, turns: f64) -> Vec<Location> {
    let n = ((TAU * r * turns).hypot(height) * 4.0).clamp(8.0, MOST_POINTS) as usize;
    (0..=n)
        .map(|i| i as f64 / n as f64)
        .map(|part| {
            let (s, c) = (part * turns * TAU).sin_cos();
            Location { pos: l.pos + Pos::new(c * r, part * height, s * r), ..l }
        })
        .collect()
}
fn line(a: Location, b: Location, step: f64) -> Vec<Location> {
    let n = (a.pos.distance(b.pos) / step.max(0.01)).round().clamp(1.0, MOST_POINTS) as usize;
    (0..=n).map(|i| Location { pos: a.pos + (b.pos - a.pos) * (i as f64 / n as f64), ..a }).collect()
}
/// The 12 edges of a box.
fn edges(a: Location, b: Location, step: f64) -> Vec<Location> {
    let (p, q) = (a.pos, b.pos);
    let at = |x, y, z| Location { pos: Pos::new(x, y, z), ..a };
    let mut out = vec![];
    for (u, v) in [(false, false), (false, true), (true, false), (true, true)] {
        let pick = |second: bool, one: f64, two: f64| if second { two } else { one };
        out.extend(line(at(p.x, pick(u, p.y, q.y), pick(v, p.z, q.z)), at(q.x, pick(u, p.y, q.y), pick(v, p.z, q.z)), step));
        out.extend(line(at(pick(u, p.x, q.x), p.y, pick(v, p.z, q.z)), at(pick(u, p.x, q.x), q.y, pick(v, p.z, q.z)), step));
        out.extend(line(at(pick(u, p.x, q.x), pick(v, p.y, q.y), p.z), at(pick(u, p.x, q.x), pick(v, p.y, q.y), q.z), step));
    }
    out
}
fn points_on(r: f64, asked: Option<f64>) -> usize {
    asked.unwrap_or_else(|| (r.abs() * TAU * 3.0).max(12.0)).clamp(1.0, MOST_POINTS) as usize
}
/// Shows particles or coloured dust, to everyone near or only to some.
fn show(c: &mut C, what: usize, at: &[Location], to: Option<usize>) {
    let some = to.filter(|t| c.has(*t)).map(|t| c.players(t));
    for v in c.vals(what) {
        let p = match v {
            Value::Color(rgb) => particles("dust").color(rgb),
            v => particles(v.show().to_string()),
        };
        let p = p.count(1).spread(0.0).speed(0.0);
        for l in at {
            match &some {
                Some(to) => to.iter().for_each(|x| x.particles(l.pos, p.clone())),
                None => l.world.particles(l.pos, p.clone()),
            }
        }
    }
}

fn block(w: World, p: BlockPos) -> Value {
    Value::Block(w, p, None)
}
/// Two corners in order, if they are in the same world.
fn corners(c: &mut C, a: usize, b: usize) -> Option<(World, BlockPos, BlockPos)> {
    let (a, b) = (c.location(a)?, c.location(b)?);
    let (p, q) = (a.pos.block(), b.pos.block());
    (a.world == b.world).then(|| (a.world, BlockPos::new(p.x.min(q.x), p.y.min(q.y), p.z.min(q.z)), BlockPos::new(p.x.max(q.x), p.y.max(q.y), p.z.max(q.z))))
}
fn next_to(p: BlockPos) -> [BlockPos; 6] {
    [p.offset(0, 1, 0), p.offset(0, -1, 0), p.offset(0, 0, -1), p.offset(0, 0, 1), p.offset(-1, 0, 0), p.offset(1, 0, 0)]
}
/// All blocks of a kind that touch each other, also at corners.
fn vein(w: World, from: BlockPos, most: usize) -> Vec<BlockPos> {
    let kind = w.block(from).name();
    let (mut seen, mut out, mut next) = (HashSet::from([from]), vec![], VecDeque::from([from]));
    while let Some(p) = next.pop_front() {
        out.push(p);
        if out.len() >= most || !work(26) {
            break;
        }
        for (x, y, z) in (0..27).map(|n| (n % 3 - 1, n / 3 % 3 - 1, n / 9 - 1)) {
            let q = p.offset(x, y, z);
            if seen.insert(q) && w.block(q).name() == kind {
                next.push_back(q);
            }
        }
    }
    out
}

pub fn rows(t: &mut Table) {
    t.group("Shapes");
    t.expression(&["[(all [[of] the]|the)] points (of|on) [a] (circle|ball:(sphere|ball)) around %location% with radius %number% [(and|with) %-number% points]"], LOC, Many::Many, "Places all around another one. Without a number there are enough for particles to look like a line.", "loop points on a circle around player with radius 5 and 8 points:\n    spawn a zombie at loop-value", |c| {
        let (Some(l), Some(r)) = (c.location(0), c.num(1)) else { return vec![] };
        let asked = c.num(2);
        if c.tag("ball") { ball(l, r, points_on(r * 4.0, asked)) } else { ring(l, r, points_on(r, asked)) }
    });
    t.expression(&["[(all [[of] the]|the)] points (of|on) [a] (line|box:box) (between|from) %location% (and|to) %location% [every %-number% block[s]]"], LOC, Many::Many, "Places on the way from one to another, or on the edges of a box with these corners. A line has four of them in a block if you say nothing else.", "loop points on a line from player to {home} every 2 blocks:\n    draw 1 flame particle at loop-value", |c| {
        let (Some(a), Some(b)) = (c.location(0), c.location(1)) else { return vec![] };
        let step = c.num(2);
        match a.world == b.world {
            false => vec![],
            true if c.tag("box") => edges(a, b, step.unwrap_or(1.0)),
            true => line(a, b, step.unwrap_or(0.25)),
        }
    });
    t.expression(&["[(all [[of] the]|the)] points (of|on) [a] (spiral|helix) around %location% with radius %number% and height %number% [(and|with) %-number% turns]"], LOC, Many::Many, "Places that go around and up, from the bottom to the top.", "loop points on a spiral around player with radius 1 and height 3:\n    draw 1 flame particle at loop-value\n    wait 1 tick", |c| {
        let (Some(l), Some(r), Some(h)) = (c.location(0), c.num(1), c.num(2)) else { return vec![] };
        spiral(l, r, h, c.num(3).unwrap_or(3.0).clamp(-100.0, 100.0))
    });
    t.effect(&["(draw|show|play) [a] (circle|ball:(sphere|ball)) of %particles/colors% [(particle|dust)[s]] around %location% with radius %number% [(for|to) %-players%]", "(draw|show|play) spiral:[a] (spiral|helix) of %particles/colors% [(particle|dust)[s]] around %location% with radius %number% and height %number% [(for|to) %-players%]"], "Shapes made of particles, or of dust in a colour. Everyone near sees them, or only the players you name.", "draw a circle of flame particles around player with radius 2", |c| {
        let (l, r) = (c.location(1)?, c.num(2)?);
        let (at, to) = match c.pattern() {
            1 => (spiral(l, r, c.num(3)?, 3.0), 4),
            _ if c.tag("ball") => (ball(l, r, points_on(r * 4.0, None)), 3),
            _ => (ring(l, r, points_on(r, None)), 3),
        };
        show(c, 0, &at, Some(to));
        Some(())
    });
    t.effect(&["(draw|show|play) [a] (line|box:box) of %particles/colors% [(particle|dust)[s]] (from|between) %location% (to|and) %location% [(for|to) %-players%]"], "A line of particles, such as the beam of a wand, or the edges of a box, to show someone where an area is.", "draw a line of red dust from player's head to player's target point", |c| {
        let (a, b) = (c.location(1)?, c.location(2)?);
        if a.world != b.world {
            return None;
        }
        let at = if c.tag("box") { edges(a, b, 0.5) } else { line(a, b, 0.25) };
        show(c, 0, &at, Some(3));
        Some(())
    });

    t.group("Places and directions");
    t.expression(&["[a] random (location|point|place) within %number% (block|meter|metre)[s] (of|around) %location%"], LOC, Many::One, "A place by chance on the same height, at most so far away.", "spawn a zombie at random location within 10 blocks of player", |c| {
        let (r, l) = (c.num(0)?, c.location(1)?);
        // the root makes all places as likely, not the middle more than the edge
        let (far, (s, co)) = (crate::host::random_f64().sqrt() * r, (crate::host::random_f64() * TAU).sin_cos());
        Some(Location { pos: l.pos + Pos::new(co * far, 0.0, s * far), ..l })
    });
    t.expression(&["[the] chunk (id|key|name) of %locations%", "%locations%'[s] chunk (id|key|name)"], TEXT, Many::As(0), "A name for the chunk, 16 by 16 blocks, that something is in: world and numbers, such as `world 3 -2`. Good as an index for land that belongs to someone.", "set {land::%chunk id of player%} to player", |c| {
        c.locations(0).into_iter().map(|l| (l.pos.block(), crate::value::world_name(l.world))).map(|(p, w)| format!("{w} {} {}", p.x >> 4, p.z >> 4)).collect::<Vec<_>>()
    });
    t.condition(&["%location% {is} in the same chunk as %location%"], "Are two places in the same square of 16 by 16 blocks?", "if player is in the same chunk as {shop}:\n    send \"Welcome to the shop\"", |c| {
        let mut chunk = |n| c.location(n).map(|l| (l.world, l.pos.block().x >> 4, l.pos.block().z >> 4));
        let (a, b) = (chunk(0), chunk(1));
        a.is_some() && a == b
    });

    t.group("Blocks");
    t.expression(&["[(all [[of] the]|the)] blocks (next to|touching) %blocks%"], BLOCK, Many::Many, "The six blocks at the sides of a block, above and below it.", "loop blocks next to event-block:\n    if loop-block is lava:\n        send \"&cCareful, lava!\"", |c| {
        c.blocks(0).into_iter().flat_map(|(w, p)| next_to(p).map(|p| block(w, p))).collect::<Vec<_>>()
    });
    t.expression(&["[(all [[of] the]|the)] blocks (connected|attached) to %block% [up to %-number%]"], BLOCK, Many::Many, "The block and all of the same kind that touch it, one after another: a whole vein of ore or the trunk of a tree. At most 100 if you don't say how many.", "on break of any ore:\n    break blocks connected to event-block using player's tool", |c| {
        let most = c.num(1).unwrap_or(100.0).clamp(1.0, 10_000.0) as usize;
        c.blocks(0).into_iter().flat_map(|(w, p)| vein(w, p, most).into_iter().map(move |p| block(w, p))).collect::<Vec<_>>()
    });
    t.expression(&["[(all [[of] the]|the)] (walls:wall[s]|floor:floor|roof:(roof|ceiling)|frame:(frame|edges)|shell) blocks (between|from) %location% (and|to) %location%"], BLOCK, Many::Many, "Parts of a box with two corners: its four walls, floor, roof, the frame of its edges, or everything around it.", "set wall blocks between {a} and {b} to glass", |c| {
        let Some((w, p, q)) = corners(c, 0, 1) else { return vec![] };
        let part = ["walls", "floor", "roof", "frame"].into_iter().find(|t| c.tag(t));
        let size = |a: i32, b: i32| (i64::from(b) - i64::from(a) + 1) as usize;
        if size(p.x, q.x).saturating_mul(size(p.y, q.y)).saturating_mul(size(p.z, q.z)) > MOST_BLOCKS * 50 {
            complain("this box is too big".into());
            return vec![];
        }
        let mut out = vec![];
        for y in p.y..=q.y {
            for x in p.x..=q.x {
                for z in p.z..=q.z {
                    let (side, front, level) = (x == p.x || x == q.x, z == p.z || z == q.z, y == p.y || y == q.y);
                    let fits = match part {
                        Some("walls") => side || front,
                        Some("floor") => y == p.y,
                        Some("roof") => y == q.y,
                        Some(_) => u8::from(side) + u8::from(front) + u8::from(level) >= 2,
                        None => side || front || level,
                    };
                    if fits && out.len() < MOST_BLOCKS {
                        out.push(block(w, BlockPos::new(x, y, z)));
                    }
                }
            }
        }
        out
    });
    t.effect(&["clone [all] [the] blocks (between|within|from) %location% (and|to) %location% to %location%"], "Copies a part of the world with chests and signs, at most 32768 blocks. The last place is the corner with the lowest numbers. Good to bring an arena back after a game.", "clone the blocks between {arena copy::1} and {arena copy::2} to {arena}", |c| {
        let (w, p, q) = corners(c, 0, 1)?;
        let to = c.location(2)?;
        let t = to.pos.block();
        let from = names(w);
        run_command(format!("execute in {from} run clone from {from} {} {} {} {} {} {} to {} {} {} {}", p.x, p.y, p.z, q.x, q.y, q.z, names(to.world), t.x, t.y, t.z));
        Some(())
    });
    t.effect(&["set [the] biome (between|within|from) %location% (and|to) %location% to %biome%"], "Changes the biome of a box: colours of grass and water, weather and mobs.", "set the biome between {a} and {b} to desert", |c| {
        let ((w, p, q), biome) = (corners(c, 0, 1)?, c.text(2)?.to_lowercase().replace(' ', "_"));
        crate::names::exists(NameKind::Biome, &biome).then(|| run_command(format!("execute in {} run fillbiome {} {} {} {} {} {} {biome}", names(w), p.x, p.y, p.z, q.x, q.y, q.z)))
    });
    t.effect(&["(grow|plant|generate) [a[n]] <.+> tree (at|on) %locations%", "(place|generate) [the] (feature:feature|structure) %text% (at|on) %locations%"], "Makes a tree of the game grow, such as oak, birch, spruce, jungle, acacia, dark oak or cherry, or places any other feature or structure by its name.", "grow a cherry tree at player", |c| {
        let what = match c.pattern() {
            0 => c.call.texts.first()?.clone(),
            _ => c.text(0)?,
        };
        let name = what.trim().to_lowercase().replace(' ', "_");
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || "_/:".contains(c)) {
            return None;
        }
        let kind = if c.pattern() == 0 || c.tag("feature") { "feature" } else { "structure" };
        for l in c.locations(if c.pattern() == 0 { 0 } else { 1 }) {
            let p = l.pos.block();
            run_command(format!("execute in {} run place {kind} {name} {} {} {}", names(l.world), p.x, p.y, p.z));
        }
        Some(())
    });
}
/// As commands call the worlds.
fn names(w: World) -> &'static str {
    if w == overworld() { "minecraft:overworld" } else if w == gourd_plugin::nether() { "minecraft:the_nether" } else { "minecraft:the_end" }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(x: f64, y: f64, z: f64) -> Location {
        overworld().at(Pos::new(x, y, z))
    }
    #[test]
    fn shapes() {
        let near = |a: Pos, b: (f64, f64, f64)| a.distance(b) < 1e-9;
        let c = ring(at(1.0, 5.0, 1.0), 2.0, 4);
        assert!(near(c[0].pos, (3.0, 5.0, 1.0)) && near(c[1].pos, (1.0, 5.0, 3.0)) && near(c[2].pos, (-1.0, 5.0, 1.0)));
        assert!(ball(at(0.0, 0.0, 0.0), 3.0, 50).iter().all(|l| (l.pos.length() - 3.0).abs() < 1e-9));
        let l = line(at(0.0, 0.0, 0.0), at(4.0, 0.0, 0.0), 2.0);
        assert_eq!(l.iter().map(|l| l.pos.x).collect::<Vec<_>>(), [0.0, 2.0, 4.0]);
        let s = spiral(at(0.0, 0.0, 0.0), 1.0, 3.0, 2.0);
        assert!(near(s[0].pos, (1.0, 0.0, 0.0)) && near(s[s.len() - 1].pos, (1.0, 3.0, 0.0)));
        let e = edges(at(0.0, 0.0, 0.0), at(2.0, 2.0, 2.0), 1.0);
        let on_edge = |p: Pos| [p.x, p.y, p.z].iter().filter(|n| **n == 0.0 || **n == 2.0).count() >= 2;
        assert!(e.len() == 36 && e.iter().all(|l| on_edge(l.pos)));
        assert_eq!(line(at(0.0, 0.0, 0.0), at(1e9, 0.0, 0.0), 0.25).len(), 10_001);
    }
}
