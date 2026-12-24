//! Mobs and everything that lives: health, effects, spawning, moving, teleporting.
use crate::names;
use crate::run::{C, last, set_last};
use crate::syntax::{Many, Table};
use crate::text::out;
use crate::types::*;
use crate::value::{Inv, ItemValue, Value, equal, is_kind};
use gourd_plugin::{Entity, Location, Pos, Slot, World, players};
use std::rc::Rc;

fn num(v: Option<&Value>, other: f64) -> f64 {
    v.and_then(Value::num).filter(|n| n.is_finite()).unwrap_or(other)
}
const EVERYWHERE: f64 = 1e7;
/// Everything in the worlds that is of these kinds.
fn all_of(kinds: &[Value], worlds: &[World]) -> Vec<Value> {
    let mut out = vec![];
    for w in worlds {
        let mut found = w.entities_near(Pos::default(), EVERYWHERE);
        found.extend(w.players().into_iter().map(Entity::from));
        for e in found {
            let v = Value::from(e);
            if fits(&v, kinds) && !out.iter().any(|o| equal(o, &v) == Some(true)) {
                out.push(v);
            }
        }
    }
    out
}
fn near(l: Location, r: f64) -> Vec<Value> {
    let mut out: Vec<Value> = l.world.entities_near(l.pos, r).into_iter().map(Value::from).collect();
    for p in l.world.players_near(l.pos, r) {
        if !out.iter().any(|o| matches!(o, Value::Player(x) if *x == p)) {
            out.push(p.into());
        }
    }
    out
}
fn fits(v: &Value, kinds: &[Value]) -> bool {
    kinds.iter().any(|k| matches!(k, Value::Kind(k) if is_kind(v, k)))
}
fn worlds() -> [World; 3] {
    [gourd_plugin::overworld(), gourd_plugin::nether(), gourd_plugin::the_end()]
}
/// Makes something appear. Items and falling things aren't mobs but work, too.
fn spawn(kind: &Value, l: Location) -> Option<Entity> {
    match kind {
        Value::Kind(k) if !names::is_group(k) && &**k != "player" => {
            let k = match &**k {
                "boat" => "oak_boat",
                "chest_boat" => "oak_chest_boat",
                k => k,
            };
            let e = l.world.spawn(k, l.pos)?;
            if l.yaw != 0.0 || l.pitch != 0.0 {
                e.teleport(l);
            }
            Some(e)
        }
        _ => None,
    }
}
/// What can be said about a mob with yes or no.
fn states(t: &mut Table) {
    let mut check = |patterns, doc, example, f: fn(Entity) -> bool| {
        t.check(patterns, doc, example, move |v, c| v.entity().is_some_and(f) != c.tag("other"));
    };
    check(&["%entities% {is} (burning|ignited|on fire)"], "Is it on fire?", "if player is burning:\n    extinguish player", |e| e.is_on_fire());
    check(&["%entities% {is} (invisible|other:visible)"], "By a potion or a script. Whether a player is hidden from another asks `can see`.", "if target entity is invisible:\n    send \"I can feel something here\"", |e| e.is_invisible());
    check(&["%entities% {is} glowing"], "Does it have a shining outline?", "if target entity is glowing:\n    send \"Found it!\"", |e| e.is_glowing());
    check(&["%entities% {is} silent"], "Was it told to make no sounds?", "if target entity is silent:\n    unsilence target entity", |e| e.is_silent());
    check(&["%entities% {has} gravity"], "Does it fall? See `disable gravity`.", "if target entity doesn't have gravity:\n    enable gravity of target entity", |e| e.has_gravity());
    check(&["%entities% {is} (a (baby|child)|other:an adult)"], "Is an animal, a villager or a zombie young?", "if target entity is a baby:\n    send \"How cute\"", |e| e.is_baby());
    check(&["%entities% {is} (tamed|domesticated|other:untamed)"], "Does an animal belong to someone?", "if target entity is tamed:\n    send \"Somebody's pet\"", |e| e.is_tamed());
    check(&["%entities% {is} sitting"], "Was a pet told to sit?", "if target entity is sitting:\n    send \"Good dog\"", |e| e.is_sitting());
    check(&["%entities% {is} (sleeping|asleep)"], "Is a player in a bed?", "if player is sleeping:\n    send action bar \"Good night\"", |e| e.is_sleeping());
    check(&["%entities% {is} gliding"], "Does a player fly with an elytra?", "if player is gliding:\n    push player up with speed 1", |e| e.is_gliding());
    check(&["%entities% {is} swimming"], "Does a player swim? Standing in water is `is in water`.", "if player is swimming:\n    send action bar \"Splash\"", |e| e.is_swimming());
    t.effect(&["make %entities% [(a|an)] (baby|child|old:(adult|grown up))"], "Makes animals, villagers and zombies young or old.", "make last spawned entity a baby", |c| {
        let baby = !c.tag("old");
        c.entities(0).iter().filter(|e| !e.is_player()).for_each(|e| e.set_baby(baby));
    });
    t.effect(&["(tame|domesticate) %entities% [(for|to) %-player%]", "(untame|undomesticate) %entities%"], "Makes animals the pets of someone, or wild again. Without a name it is for the player of the event.", "tame last spawned entity for player", |c| {
        let owner = c.one(1).and_then(|v| v.entity()).and_then(|e| e.as_player()).or_else(|| c.ev_player());
        for e in c.entities(0) {
            if c.pattern() == 1 { e.untame() } else if let Some(p) = owner { e.tame(p) }
        }
    });
    t.property("(owner|tamer)", "entities", PLAYER, "Whom a pet belongs to; it can be someone who is offline.", "if owner of target entity is player:\n    send \"That's your dog\"", |v, _| v.entity().and_then(|e| e.owner()).and_then(|id| crate::value::player_from_uuid(&id)))
        .settable(PLAYER, |v, new, _| match (v.entity(), new) {
            (Some(e), Some(Value::Player(p))) => e.tame(*p),
            (Some(e), None) => e.untame(),
            _ => {}
        });
}
pub fn direction_to(from: Pos, to: Pos) -> Pos {
    let d = to - from;
    let l = d.length();
    if l < 1e-9 { Pos::default() } else { d * (1.0 / l) }
}
/// The part of the armour or a hand.
fn equipment(e: Entity, slot: Slot) -> Option<Value> {
    e.as_player().map(|p| {
        let n = match slot {
            Slot::Hand => p.hotbar_slot() as usize,
            Slot::Boots => 36,
            Slot::Leggings => 37,
            Slot::Chestplate => 38,
            Slot::Helmet => 39,
            _ => 40,
        };
        Value::Slot(Inv::Player(p), n)
    })
}
fn wear_slot(c: &C) -> Slot {
    match () {
        () if c.tag("helmet") => Slot::Helmet,
        () if c.tag("chestplate") => Slot::Chestplate,
        () if c.tag("leggings") => Slot::Leggings,
        () if c.tag("boots") => Slot::Boots,
        () if c.tag("off") => Slot::OffHand,
        () => Slot::Hand,
    }
}
/// Where something of this kind is worn.
fn wears(id: &str) -> Slot {
    match () {
        () if id.ends_with("_chestplate") || id == "elytra" => Slot::Chestplate,
        () if id.ends_with("_leggings") => Slot::Leggings,
        () if id.ends_with("_boots") => Slot::Boots,
        () if id.ends_with("_helmet") || id.ends_with("_head") || id.ends_with("_skull") || id == "carved_pumpkin" => Slot::Helmet,
        () if id == "shield" => Slot::OffHand,
        () => Slot::Hand,
    }
}

pub fn rows(t: &mut Table) {
    t.group("Mobs and health");
    t.effect(&["(spawn|summon) %number% [of] %entitytypes% [%-direction% %locations%]", "(spawn|summon) %entitytypes% [%-direction% %locations%]"], "Makes mobs appear. Lines below it can change the mob: there it is `event-entity`. Afterwards it is `last spawned entity`.", "spawn a zombie at player's location:\n    set display name of event-entity to \"&cBoss\"\n    set max health of event-entity to 50", |c| {
        let (n, k, d) = if c.pattern() == 0 { (c.int(0).unwrap_or(0).clamp(0, 500), 1, 2) } else { (1, 0, 1) };
        let kinds = c.vals(k);
        for l in c.places(d, d + 1) {
            for _ in 0..n {
                for k in &kinds {
                    match spawn(k, l) {
                        Some(e) => set_last("entity", Value::Entity(e)),
                        None => crate::server::unknown("mob to spawn", &k.show()),
                    }
                }
            }
        }
    })
    .with_body("entity");
    t.effect(&["(create|spawn) [a] hologram [(with [the] text|named|with name)] %texts% [%-direction% %locations%]"], "Text that floats in the air. Change it with `set display name of ... to`, remove it with `delete`.", "create hologram \"&6Welcome\" above player\nset {hologram} to last spawned entity", |c| {
        let text = out(&c.texts(0).join("\n"));
        for l in c.places(1, 2) {
            if let Some(e) = l.world.hologram(l.pos, &text) {
                set_last("entity", Value::Entity(e));
            }
        }
    })
    .with_body("entity");
    t.expression(&["[the] [last[ly]] (spawned|summoned|shot|dropped|created) (entity|mob|item|projectile|hologram|%-*entitytype%)"], ENTITY, Many::One, "The newest thing that a script made appear.", "spawn a pig at player\nset {pet::%player%} to last spawned entity", |_| last("entity"));
    t.effect(&["(shoot|launch|fire) [a[n]] %entitytype% [from %entities/locations%] [(at|with) (speed|velocity) %-number%]", "(make|let) %entities/locations% (shoot|launch|fire) [a[n]] %entitytype% [(at|with) (speed|velocity) %-number%]"], "Shoots an arrow, snowball, fireball and so on where someone looks.", "make player shoot an arrow with speed 3", |c| {
        let (k, from) = if c.pattern() == 0 { (0, 1) } else { (1, 0) };
        let (kind, speed) = (c.one(k)?.show().replace(' ', "_"), c.num(2).unwrap_or(1.5));
        let sources = c.vals(from);
        for v in sources {
            let l = v.location()?;
            let start = v.entity().map_or(l.pos, |e| e.eye_position());
            let e = match v.entity().and_then(|e| e.as_player()) {
                Some(p) => p.shoot(&kind, speed),
                None => l.world.shoot(&kind, start + l.direction(), l.direction() * speed, 2.0, v.entity()),
            };
            if let Some(e) = e {
                set_last("entity", Value::Entity(e));
            }
        }
        Some(())
    });
    t.effect(&["kill %entities%"], "Kills mobs or players.", "kill all zombies in radius 10 of player", |c| c.entities(0).iter().for_each(|e| e.kill()));
    t.effect(&["(damage|hurt) %entities% by %number% [heart[s]] [(because of|by) %-entity%]", "(make|let) %entity% (damage|hurt) %entities% by %number% [heart[s]]"], "Takes health away, in hearts.", "damage player by 2 hearts", |c| {
        let (who, n, by) = if c.pattern() == 0 { (0, 1, 2) } else { (1, 2, 0) };
        let (n, by) = (c.num(n)?.clamp(0.0, 1e6) * 2.0, c.entity(by));
        for e in c.entities(who) {
            match by {
                Some(a) => e.damage_by(n, a),
                None => e.damage(n),
            }
        }
        Some(())
    });
    t.effect(&["heal %entities% [by %-number% [heart[s]]]"], "Gives health back, all of it or some hearts.", "heal player by 3 hearts", |c| {
        let n = c.num(1).map(|n| n * 2.0);
        for e in c.entities(0) {
            match n {
                Some(n) => e.heal(n),
                None => e.set_health(e.max_health()),
            }
        }
    });
    t.property("max[imum] health", "entities", NUM, "The most health something can have, in hearts.", "set player's max health to 15", |v, _| v.entity().map(|e| e.max_health() as f64 / 2.0)).settable(NUM, |v, new, _| {
        if let Some(e) = v.entity() {
            e.set_max_health((num(new, 10.0) * 2.0).clamp(1.0, 1024.0) as f32);
        }
    });
    t.effect(&["(set fire to|ignite) %entities% [for %-timespan%]", "(set|light) %entities% on fire [for %-timespan%]"], "Lets someone burn, 8 seconds if no time is given.", "ignite player for 3 seconds", |c| {
        let time = c.ticks(1).unwrap_or(160);
        c.entities(0).iter().for_each(|e| e.set_on_fire(gourd_plugin::ticks(time)));
    });
    t.effect(&["extinguish %entities%"], "Puts out the fire.", "extinguish player", |c| c.entities(0).iter().for_each(|e| e.set_on_fire(gourd_plugin::ticks(0))));
    t.property("health", "entities", NUM, "How much health something has, in hearts. A player normally has 10.", "set player's health to 10", |v, _| v.entity().map(|e| e.health() as f64 / 2.0)).settable(NUM, |v, new, _| {
        if let Some(e) = v.entity() {
            e.set_health(num(new, e.max_health() as f64 / 2.0).max(0.0) * 2.0);
        }
    });
    t.effect(
        &["(apply|grant) [potion of] %potion effect types% [potion] [[[of] tier] %-number%] to %entities% [for %-timespan%]", "(affect|afflict) %entities% with [[potion of] %potion effect types%] [potion] [[[of] tier] %-number%] [for %-timespan%]", "give %entities% [potion of] %potion effect types% [potion] [[[of] tier] %-number%] for %timespan%"],
        "Gives a potion effect. Without a time it lasts 15 seconds.",
        "apply speed 2 to player for 30 seconds",
        |c| {
            let (fx, level, who) = if c.pattern() == 0 { (0, 1, 2) } else { (1, 2, 0) };
            let (fx, level, time) = (c.vals(fx), c.int(level).unwrap_or(1).clamp(1, 256), c.ticks(3).unwrap_or(300));
            for e in c.entities(who) {
                for f in &fx {
                    if let Value::Effect(f) = f {
                        e.effect(f, level, gourd_plugin::ticks(time));
                    }
                }
            }
        },
    );
    t.effect(&["(remove|clear) %potion effect types% from [the] [active] potion effects (of|on) %entities%"], "Ends some effects.", "remove speed and night vision from the potion effects of player", |c| {
        for e in c.entities(1) {
            c.vals(0).iter().for_each(|v| if let Value::Effect(x) = v { e.remove_effect(&**x) });
        }
    });
    t.effect(&["(remove|clear|delete) [all [[of] the]] potion effects (from|of) %entities%", "(remove|clear|delete) [all [[of] the]] %entities%'[s] potion effects"], "Ends all effects.", "remove all potion effects from player", |c| c.entities(0).iter().for_each(|e| e.clear_effects()));
    t.condition(
        &["%entities% {has} [the] [potion] [effect[s]] [of] %*potion effect types% [(effect|potion)] [active]", "%entities% {has} [(the|a|an)] (potion|potion effect) [of] %potion effect types% [active]"],
        "Is a potion effect working on them?",
        "if player has night vision:\n    send \"You can see in the dark\"",
        |c| {
            let (want, any) = (c.vals(1), c.is_or(1));
            let not = c.tag("not");
            let ok = c.entities(0).iter().all(|e| {
                let have = e.effects();
                let mut has = |w: &Value| matches!(w, Value::Effect(w) if have.iter().any(|h| *h.0 == **w));
                (if any { want.iter().any(&mut has) } else { want.iter().all(&mut has) }) != not
            });
            ok != not
        },
    );
    t.expression(&["[the] (level|tier) of [the] [potion] [effect] %potion effect type% (of|on) %entity%", "[the] %potion effect type% (level|tier) of %entity%"], NUM, Many::One, "How strong a potion effect is; 0 without it.", "send \"%level of speed of player%\"", |c| {
        let (Some(Value::Effect(w)), Some(e)) = (c.one(0), c.entity(1)) else { return 0.0 };
        e.effects().iter().find(|h| *h.0 == *w).map_or(0.0, |h| h.1.into())
    });
    t.expression(&["[(all [[of] the]|the)] [active] potion effects (of|on) %entities%"], EFFECT, Many::Many, "The potion effects someone has.", "loop potion effects of player:\n    send \"%loop-value%\"", |c| {
        c.entities(0).iter().flat_map(|e| e.effects()).map(|e| Value::Effect(e.0.as_str().into())).collect::<Vec<_>>()
    });
    t.effect(&["(remove|clear) [potion of] %potion effect types% [potion] [effect] from %entities%"], "Ends an effect.", "remove speed from player", |c| {
        let fx = c.vals(0);
        for e in c.entities(1) {
            for f in &fx {
                if let Value::Effect(f) = f {
                    e.remove_effect(f);
                }
            }
        }
    });
    t.effect(&["poison %entities% [for %-timespan%]"], "Poisons someone.", "poison player for 5 seconds", |c| {
        let time = c.ticks(1).unwrap_or(300);
        c.entities(0).iter().for_each(|e| e.effect("poison", 1, gourd_plugin::ticks(time)));
    });
    t.effect(&["(cure|unpoison) %entities% [(from|of) poison]"], "Ends poison.", "cure player", |c| c.entities(0).iter().for_each(|e| e.remove_effect("poison")));
    t.effect(&["(make|turn) %entities% (invisible|not:visible)"], "Hides someone; armour can still be seen.", "make player invisible", |c| {
        let on = !c.tag("not");
        c.entities(0).iter().for_each(|e| e.set_invisible(on));
    });
    t.effect(&["(make|let) %entities% [not:(not|stop)] glow[ing]", "(make|let) %entities% not:stop glowing"], "A shining outline that can be seen through walls.", "make target entity glow", |c| {
        let on = !c.tag("not");
        c.entities(0).iter().for_each(|e| e.set_glowing(on));
    });
    t.effect(&["(silence|not:unsilence) %entities%", "make %entities% [not:not] silent"], "Lets mobs make no sounds.", "silence last spawned entity", |c| {
        let on = !c.tag("not");
        c.entities(0).iter().for_each(|e| e.set_silent(on));
    });
    t.effect(&["(enable|off:disable) gravity (of|for) %entities%", "set gravity of %entities% to (true|on|off:(false|off))", "set gravity of %entities% (on|off:off)"], "Does it fall?", "disable gravity of last spawned entity", |c| {
        let on = !c.tag("off");
        c.entities(0).iter().for_each(|e| e.set_gravity(on));
    });
    t.effect(&["(show|off:hide) [the] (custom|display)[ ]name of %entities%"], "Mobs with a name always show it in Gourd; hiding removes the name.", "hide custom name of last spawned entity", |c| {
        if c.tag("off") {
            c.entities(0).iter().filter(|e| !e.is_player()).for_each(|e| e.set_name(""));
        }
    });
    t.effect(&["(make|let|force) %entities% [to] (ride|mount) [(in|on)] %entity%"], "Puts someone on something.", "make player ride target entity", |c| {
        let on = c.entity(1)?;
        c.entities(0).iter().filter(|e| **e != on).for_each(|e| e.ride(on));
        Some(())
    });
    t.effect(&["(make|let|force) %entities% [to] (dismount|(dismount|leave) [(from|of)] (any|the[ir]|his|her|a) vehicle[s])", "(eject|dismount) %entities%"], "Lets someone get off.", "make player dismount", |c| c.entities(0).iter().for_each(|e| e.stop_riding()));
    t.property("vehicle[s]", "entities", ENTITY, "What someone rides on.", "kill player's vehicle", |v, _| v.entity().and_then(|e| e.vehicle()));
    t.effect(
        &["equip %entities% with %items%", "make %entities% wear %items%"],
        "Puts on armour, or into the hand.",
        "equip last spawned entity with diamond helmet and iron sword",
        |c| {
            let items = c.items(1);
            for e in c.entities(0) {
                for i in &items {
                    let i = i.pick();
                    let slot = wears(i.kind());
                    match e.as_player() {
                        Some(p) => p.set_item(slot, i),
                        None => e.equip(slot, i),
                    }
                }
            }
        },
    );
    t.property("(helmet:helmet|chestplate:chestplate|leggings:(leggings|legs)|boots:boots) [slot]", "entities", SLOT, "What someone wears.", "set player's helmet to diamond helmet", |v, c| {
        let slot = wear_slot(c);
        v.entity().and_then(|e| equipment(e, slot))
    });
    t.property("armo[u]r [contents|items]", "entities", SLOT, "Everything someone wears.", "clear player's armor", |v, _| v.entity().into_iter().filter(|e| e.is_player()).flat_map(|e| [Slot::Helmet, Slot::Chestplate, Slot::Leggings, Slot::Boots].map(|s| equipment(e, s))).flatten().collect::<Vec<_>>()).many();
    t.expression(
        &["[the] ([held] (tool|item)|weapon|held item) of %entities%", "%entities%'[s] ([held] (tool|item)|weapon|held item)", "[the] off:off[( |-)]hand (tool|item) of %entities%", "%entities%'[s] off:off[( |-)]hand (tool|item)", "[the] (tool|held item|weapon) [of %entities%]", "[the] item in %entities%'[s] [main] hand"],
        SLOT,
        Many::As(0),
        "What someone holds.",
        "if player's tool is a diamond sword:\n    send \"Nice sword\"",
        |c| {
            let slot = wear_slot(c);
            // `item of event-entity` is also what lies there
            c.entities(0).into_iter().filter_map(|e| e.dropped_item().map(Value::from).or_else(|| equipment(e, slot))).collect::<Vec<_>>()
        },
    );
    t.property("type", "entities", KIND, "What kind of mob something is.", "send \"%type of target entity%\"", |v, _| v.entity().map(|e| Value::Kind(e.kind().as_str().into())));
    t.property("(age|time lived|time alive)", "entities", SPAN, "How long it has been there.", "if age of event-entity > 5 minutes:\n    delete event-entity", |v, _| v.entity().map(|e| Value::Span(e.age() as i64 * 50)));

    t.expression(&["[all [[of] the]|the] %*entitytypes% [(in|of) [world[s]] %-worlds%]", "[(all [[of] the]|the)] entities of type[s] %entitytypes% [(in|of) [world[s]] %-worlds%]"], ENTITY, Many::Many, "All mobs of a kind in the loaded part of the worlds.", "kill all zombies in player's world", |c| {
        let kinds = c.vals(0);
        let w: Vec<World> = c.vals(1).iter().filter_map(|w| if let Value::World(w) = w { Some(*w) } else { None }).collect();
        if !c.has(1) { all_of(&kinds, &worlds()) } else { all_of(&kinds, &w) }
    });
    t.expression(
        &["[all [[of] the]|the] %*entitytypes% (within|[with]in radius) %number% [(block[s]|met(er|re)[s])] (around|of) %location%", "[all [[of] the]|the] %*entitytypes% (around|near) %location% in radius %number%"],
        ENTITY,
        Many::Many,
        "All mobs or players near a place.",
        "loop all players in radius 10 of player:\n    send \"Hi\" to loop-value",
        |c| {
            let (r, l) = if c.pattern() == 0 { (1, 2) } else { (2, 1) };
            let kinds = c.vals(0);
            let (Some(l), Some(r)) = (c.location(l), c.num(r)) else { return vec![] };
            near(l, r).into_iter().filter(|v| fits(v, &kinds)).collect::<Vec<_>>()
        },
    );
    t.expression(&["[the] (nearest|closest) %*entitytype% [[relative] to %entity/location%]", "[the] %*entitytype% (nearest|closest) to %entity/location%"], ENTITY, Many::One, "The mob or player that is closest, but not the one that asks.", "send \"%nearest player to player%\"", |c| {
        let kinds = c.vals(0);
        let from = c.one(1)?;
        let l = from.location()?;
        let all = if kinds.iter().any(|k| matches!(k, Value::Kind(k) if &**k == "player")) { players().into_iter().filter(|p| p.world() == l.world).map(Value::from).collect() } else { near(l, 128.0) };
        all.into_iter().filter(|v| fits(v, &kinds) && equal(v, &from) != Some(true)).filter_map(|v| Some((v.location()?.pos.distance(l.pos), v))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    });
    t.expression(&["[the] target[ed] [%-*entitytype%] [entity] [of %entities%]", "%entities%'[s] target[ed] [%-*entitytype%] [entity]"], ENTITY, Many::As(1), "The mob or player that a player looks at, or that a mob attacks. For mobs it can be changed.", "damage player's target by 1 heart", |c| {
        let (kind, who) = if c.pattern() == 0 { (0, 1) } else { (1, 0) };
        let kinds = c.vals(kind);
        let seen = |e: Entity| e.as_player().map_or_else(|| e.target(), |p| p.target_entity(100.0));
        c.entities(who).into_iter().filter_map(seen).map(Value::from).filter(|v| kinds.is_empty() || fits(v, &kinds)).collect::<Vec<_>>()
    })
    .changed(ENTITY, |c, mode, new| {
        let to = if mode == crate::syntax::Mode::Set { new.first().and_then(Value::entity) } else { None };
        c.entities(if c.pattern() == 0 { 1 } else { 0 }).into_iter().filter(|e| !e.is_player()).for_each(|e| e.set_target(to));
    });
    t.expression(&["[a] random %*entitytype% [out] of %entities%"], ENTITY, Many::One, "One of the mobs of a kind by chance.", "kill random zombie of all mobs", |c| {
        let kinds = c.vals(0);
        let mut all: Vec<Value> = c.vals(1).into_iter().filter(|v| fits(v, &kinds)).collect();
        if all.is_empty() { None } else { Some(all.swap_remove(crate::host::random(0, all.len() as i64 - 1) as usize)) }
    });
    states(t);
    t.check(&["%entities% {is} (alive|dead:dead)"], "Does it live?", "if {boss} is alive:\n    broadcast \"The boss is still there\"", |v, c| {
        let alive = v.entity().is_some_and(|e| e.exists() && e.as_player().map_or_else(|| e.health() > 0.0, |p| !p.is_dead()));
        alive != c.tag("dead")
    });
    t.check(&["%entities% {is} [still] (valid|there)"], "Is it still in the world?", "if {boss} is valid:\n    kill {boss}", |v, _| v.entity().is_some_and(|e| e.exists()));
    t.check(&["%entities% {is} on [the] ground"], "Does it stand on something?", "if player is on ground:\n    push player up with speed 1", |v, _| v.entity().is_some_and(|e| e.on_ground()));
    t.check(&["%entities% {is} (in|within|swimming in) (water|lava:lava)", "%entities% {is} wet"], "Is it in water or lava?", "if player is in water:\n    send \"Splash\"", |v, c| {
        let Some(l) = v.location() else { return false };
        let b = l.world.block(l.pos.block());
        if c.tag("lava") { b.name() == "lava" } else { b.name() == "water" || b.property("waterlogged") == Some("true") }
    });
    t.check(&["%entities% {is} riding [%-entitytypes%]"], "Does it sit on something?", "if player is riding a pig:\n    send \"Oink\"", |v, c| {
        let kinds = c.vals(1);
        v.entity().and_then(|e| e.vehicle()).is_some_and(|x| kinds.is_empty() || fits(&x.into(), &kinds))
    });
    t.check(&["%entities% {is} (holding|wielding) %items% [in [main] hand]", "%entities% ha(s|ve) %items% in [main] hand"], "What does someone hold?", "if player is holding a stick:\n    send \"Magic\"", |v, c| {
        let what = c.items(1);
        let held = v.entity().and_then(|e| e.as_player()).map(|p| p.held_item());
        held.is_some_and(|h| what.iter().any(|w| w.matches(&h)))
    });
    t.check(&["%entities% {is} wearing %items%"], "What does someone wear?", "if player is wearing a diamond helmet:\n    send \"Safe\"", |v, c| {
        let (what, any) = (c.items(1), c.is_or(1));
        let Some(p) = v.entity().and_then(|e| e.as_player()) else { return false };
        let worn = [Slot::Helmet, Slot::Chestplate, Slot::Leggings, Slot::Boots].map(|s| p.item(s));
        let has = |w: &Rc<ItemValue>| worn.iter().any(|i| w.matches(i));
        if any { what.iter().any(has) } else { !what.is_empty() && what.iter().all(has) }
    });
    t.check(&["%entities% {has} [a] [direct] line of sight to %entities%", "%entities% {can} see %entities%"], "Is nothing between them?", "if player has line of sight to target entity:\n    send \"There\"", |v, c| {
        let Some(a) = v.entity() else { return false };
        c.entities(1).iter().all(|b| {
            let (from, to) = (a.eye_position(), b.eye_position());
            let d = from.distance(to);
            a.world() == b.world() && (d < 0.1 || a.world().raycast(from, direction_to(from, to), d, false).is_none())
        })
    });

    t.group("Moving and teleporting");
    t.effect(&["[(make|let|force)] teleport[s] %entities% (to|%-direction%) %location%", "tp %entities% to %location%"], "Moves someone to a place, player or world spawn.", "teleport player to {home::%player%}", |c| {
        let l = if c.pattern() == 1 { c.location(1) } else { c.places(1, 2).into_iter().next() }?;
        for e in c.entities(0) {
            // blocks have no view direction, so keep the old one
            let mut to = l;
            if to.yaw == 0.0 && to.pitch == 0.0 {
                let old = e.location();
                (to.yaw, to.pitch) = (old.yaw, old.pitch);
            }
            e.teleport(to);
        }
        Some(())
    });
    t.effect(
        &["(push|thrust|launch|knock[back]) [the] %entities% [(along|in)] %direction% [(at|with) [a] (speed|velocity|force) [of] %-number%]", "(push|thrust|pull) %entities% (towards|away:away from) %location% [(at|with) [a] (speed|velocity|force) [of] %-number%]", "(push|thrust|launch) [the] %entities% in [the] direction of [the] %entity/location% [(at|with) [a] (speed|velocity|force) [of] %-number%]"],
        "Gives a push. Speed 1 is a small jump.",
        "push player upwards with speed 1.5",
        |c| {
            let speed = c.num(2);
            if c.pattern() == 2 {
                let d = c.location(1)?.direction() * speed.unwrap_or(1.0);
                c.entities(0).iter().for_each(|e| e.set_velocity(e.velocity() + d));
                return Some(());
            }
            if c.pattern() == 1 {
                let to = c.location(1)?;
                for e in c.entities(0) {
                    let d = direction_to(e.position(), to.pos) * if c.tag("away") { -1.0 } else { 1.0 };
                    e.set_velocity(e.velocity() + d * speed.unwrap_or(1.0));
                }
                return Some(());
            }
            let Some(Value::Dir(steps)) = c.one(1) else { return None };
            for e in c.entities(0) {
                let l = e.location();
                let d = crate::run::value_move(l, &steps).pos - l.pos;
                let d = match speed {
                    Some(s) => direction_to(Pos::default(), d) * s,
                    None => d,
                };
                e.set_velocity(e.velocity() + d);
            }
            Some(())
        },
    );
    t.property("velocit(y|ies)", "entities", VECTOR, "How fast and where something flies.", "set velocity of player to vector(0, 2, 0)", |v, _| v.entity().map(|e| e.velocity())).settable(VECTOR, |v, new, _| {
        if let Some(e) = v.entity() {
            e.set_velocity(if let Some(Value::Vector(v)) = new { *v } else { Pos::default() });
        }
    });
    t.effect(&["(force|make) %entities% [to] (face [towards]|look [(at|towards)]) %location%"], "Turns someone towards a place.", "make player look at {spawn}", |c| {
        let to = c.one(1)?;
        let to = to.entity().map(|e| e.eye_position()).or(to.location().map(|l| l.pos))?;
        for e in c.entities(0) {
            let mut l = e.location();
            let d = to - e.eye_position();
            l.yaw = (-d.x).atan2(d.z).to_degrees() as f32;
            l.pitch = -d.y.atan2(d.x.hypot(d.z)).to_degrees() as f32;
            e.teleport(l);
        }
        Some(())
    });
    t.property("(head|eye[s]) [location[s]]", "entities", LOC, "Where the eyes are.", "set {_l} to eye location of player", |v, _| v.entity().map(|e| Location { pos: e.eye_position(), ..e.location() }));

    // items that lie around
    t.property("item [inside]", "entities", ITEM, "The item of a dropped item.", "send \"%item of event-entity%\"", |v, _| v.entity().and_then(|e| e.dropped_item()));
}
