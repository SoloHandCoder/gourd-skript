//! What makes mobs and players special: attributes, invulnerability, how long someone is away. Also the world border and the
//! speed of the game. The plugin API has no calls for some of this, so it is done with the commands of the server.
use crate::run::{C, complain};
use crate::server;
use crate::syntax::{Many, Mode, Table};
use crate::text::uncolored;
use crate::types::*;
use crate::value::{Value, entity_uuid};
use gourd_plugin::{Entity, Location, Player, World, overworld, run_command};

/// As the console, in the right world.
fn at(w: World, command: String) {
    let name = if w == gourd_plugin::nether() { "the_nether" } else if w == gourd_plugin::the_end() { "the_end" } else { "overworld" };
    run_command(if w == overworld() { command } else { format!("execute in minecraft:{name} run {command}") });
}
/// Names in commands: nothing in them can be read as something else.
fn plain(name: &str) -> Option<String> {
    let n = name.trim().to_lowercase().replace(' ', "_");
    (!n.is_empty() && n.len() < 200 && n.chars().all(|c| c.is_ascii_alphanumeric() || "_-./:".contains(c))).then_some(n)
}
fn mobs(c: &mut C, slot: usize) -> Vec<Entity> {
    c.entities(slot).into_iter().filter(|e| !e.is_player()).collect()
}
fn merge(e: Entity, nbt: &str) {
    run_command(format!("data merge entity {} {nbt}", entity_uuid(e)));
}

pub fn rows(t: &mut Table) {
    mobs_and_health(t);
    players(t);
    bars(t);
    worlds(t);
}

/// Tag and name of the attribute.
const ATTRIBUTES: [(&str, &str); 12] = [
    ("size", "scale"),
    ("jump", "jump_strength"),
    ("step", "step_height"),
    ("damage", "attack_damage"),
    ("pace", "attack_speed"),
    ("walk", "movement_speed"),
    ("knock", "knockback_resistance"),
    ("reach", "block_interaction_range"),
    ("fall", "safe_fall_distance"),
    ("follow", "follow_range"),
    ("pull", "gravity"),
    ("armour", "armor"),
];
macro_rules! attributes {
    ($before:literal, $after:literal) => {
        concat!($before, "(size:(scale|body size)|jump:jump (strength|power)|step:step height|damage:attack damage|pace:attack speed|walk:movement speed|knock:knockback resistance|reach:reach|fall:safe fall distance|follow:follow range|pull:gravity strength|armour:base armo[u]r)", $after)
    };
}
fn attribute(c: &C) -> &'static str {
    ATTRIBUTES.iter().find(|a| c.tag(a.0)).map_or("scale", |a| a.1)
}
fn mobs_and_health(t: &mut Table) {
    t.group("Mobs and health");
    t.effect(
        &[attributes!("set [the] ", " [attribute] of %entities% to %number%"), attributes!("set %entities%'[s] ", " [attribute] to %number%")],
        "Changes what mobs and players are able to do. The scale is how big someone is, 1 is normal; a jump strength of 0.42 is a player's, a step height of 1 climbs blocks without jumping. Players keep it until it is reset. Operators see a gray note in chat, because it is done with the command /attribute.",
        "set scale of player to 0.5",
        |c| {
            let (name, n) = (attribute(c), c.num(1).filter(|n| n.is_finite())?);
            c.entities(0).iter().for_each(|e| run_command(format!("attribute {} {name} base set {n}", entity_uuid(*e))));
            Some(())
        },
    );
    t.effect(&[attributes!("reset [the] ", " [attribute] of %entities%"), attributes!("reset %entities%'[s] ", " [attribute]")], "Back to what is normal for this mob or player.", "reset scale of player", |c| {
        let name = attribute(c);
        c.entities(0).iter().for_each(|e| run_command(format!("attribute {} {name} base reset", entity_uuid(*e))));
    });
    t.effect(&["make %entities% (invulnerable|invincible|off:(vulnerable|vincible))", "(enable|off:disable) god mode (of|for) %entities%"], "Nothing can hurt them any more, except falling out of the world and /kill. It ends when a player leaves or the server stops.", "make player invulnerable", |c| {
        let on = !c.tag("off");
        c.entities(0).into_iter().for_each(|e| server::set_invulnerable(e, on));
    });
    t.check(&["%entities% {is} (invulnerable|invincible|off:vulnerable)", "%entities% {has} god mode"], "Was it made invulnerable by a script?", "if player is invulnerable:\n    send \"Nothing can hurt you\"", |v, c| v.entity().is_some_and(|e| server::is_invulnerable(e) != c.tag("off")));
    t.effect(&["(enable|off:disable) [the] (ai|artificial intelligence) of %entities%", "(enable|off:disable) %entities%'[s] (ai|artificial intelligence)"], "Without it a mob stands still like a statue, good for shops and decoration. It doesn't work for players.", "disable ai of last spawned entity", |c| {
        let off = u8::from(c.tag("off"));
        mobs(c, 0).into_iter().for_each(|e| merge(e, &format!("{{NoAI:{off}b}}")));
    });
    t.effect(&["(add|merge) nbt [data] %text% (to|into) %entities%"], "For everything about mobs that has no syntax of its own. The data is written as in the command /data; the Minecraft Wiki lists what each mob knows. It doesn't work for players.", "add nbt \"{powered:1b}\" to last spawned creeper", |c| {
        let nbt = uncolored(&c.text(0)?);
        let nbt = nbt.trim();
        if !nbt.starts_with('{') || !nbt.ends_with('}') || nbt.chars().any(char::is_control) {
            complain(format!("this is no data for a mob, it must begin with {{ and end with }}: {nbt}"));
            return None;
        }
        mobs(c, 1).into_iter().for_each(|e| merge(e, nbt));
        Some(())
    });
    t.effect(&["dye %entities% %color%"], "Another colour for sheep, shulkers and the collars of dogs and cats. The game has 16 of them, the nearest one is used.", "dye target entity pink", |c| {
        let Some(Value::Color(rgb)) = c.one(1) else { return };
        let n = nearest_dye(rgb);
        for e in mobs(c, 0) {
            let what = if ["wolf", "cat"].contains(&&*e.kind()) { "CollarColor" } else { "Color" };
            merge(e, &format!("{{{what}:{n}b}}"));
        }
    });
    t.effect(&["(make|let|force) %entities% [to] swing [(the[ir]|his|her|its|main)] [off:off[-| ]]((arm|hand)[s])"], "Shows how someone hits, without hurting anybody.", "make player swing arm", |c| {
        let hand = if c.tag("off") { "offhand" } else { "mainhand" };
        c.entities(0).into_iter().for_each(|e| run_command(format!("swing {} {hand}", entity_uuid(e))));
    });
    t.effect(&["(fully (heal|restore)|restore) %players%"], "All hearts and all food, and no more potion effects.", "restore player", |c| c.players(0).iter().for_each(Player::restore));

    t.group("Moving and teleporting");
    t.effect(&["randomly teleport %entities% within %number% (blocks|block|meters|metres) (of|around) %location%"], "Teleports to a safe place on the ground by chance, at most so far away. Several players go to different places.", "randomly teleport player within 1000 blocks around spawn", |c| {
        let (r, l) = (c.num(1)?.clamp(1.0, 1e6), c.location(2)?);
        for e in c.entities(0) {
            at(l.world, format!("spreadplayers {:.1} {:.1} 0 {r} false {}", l.pos.x, l.pos.z, entity_uuid(e)));
        }
        Some(())
    });
}
/// The colours of the 16 dyes in their order.
const DYES: [u32; 16] = [0xF9FFFE, 0xF9801D, 0xC74EBD, 0x3AB3DA, 0xFED83D, 0x80C71F, 0xF38BAA, 0x474F52, 0x9D9D97, 0x169C9C, 0x8932B8, 0x3C44AA, 0x835432, 0x5E7C16, 0xB02E26, 0x1D1D21];
fn nearest_dye(rgb: u32) -> usize {
    // names such as `red` mean the colours of the chat
    let far = |a: u32, b: u32| [16, 8, 0].iter().map(|s| (i64::from(a >> s & 255) - i64::from(b >> s & 255)).pow(2)).sum::<i64>();
    let named = [(0x55FF55, 5), (0x00AA00, 13), (0x55FFFF, 3), (0x00AAAA, 9), (0xFF55FF, 6), (0xAA00AA, 10), (0x0000AA, 11), (0x5555FF, 11), (0xAAAAAA, 8), (0x555555, 7), (0xFF5555, 14), (0xFFAA00, 1), (0xFFFF55, 4)];
    named.iter().find(|n| n.0 == rgb).map_or_else(|| (0..16).min_by_key(|n| far(DYES[*n], rgb)).unwrap_or(0), |n| n.1)
}

fn player(v: &Value) -> Option<Player> {
    v.entity()?.as_player()
}
fn players(t: &mut Table) {
    t.group("Players");
    t.property("(idle|afk) time", "players", SPAN, "How long someone hasn't moved, looked around, written or used a command.", "loop all players:\n    if idle time of loop-player > 10 minutes:\n        kick loop-player due to \"You were away\"", |v, _| player(v).map(|p| Value::Span(server::idle(p))));
    t.property("spectat(or|ed|ing) (target|entity)", "players", ENTITY, "Through whose eyes someone in spectator mode looks. Set it to let them do so, delete it to end it.", "set spectator target of player to {-boss}", |v, _| player(v).and_then(|p| p.spectating())).changed(ENTITY, |c, mode, new| {
        let target = match mode {
            Mode::Set => new.first().and_then(Value::entity),
            Mode::Delete | Mode::Reset => None,
            _ => return,
        };
        for p in c.players(0) {
            let id = entity_uuid(p.into());
            run_command(match target {
                Some(e) => format!("spectate {} {id}", entity_uuid(e)),
                None => format!("execute as {id} run spectate"),
            });
        }
    });
    t.effect(&["set [the] (respawn|bed) (point|location|place) of %players% to %location%", "set %players%'[s] (respawn|bed) (point|location|place) to %location%"], "Where players come back after they died, as if they had slept there.", "set respawn point of player to player's location", |c| {
        let l = c.location(1)?;
        let p = l.pos.block();
        for who in c.players(0) {
            at(l.world, format!("spawnpoint {} {} {} {} {:.1} 0", entity_uuid(who.into()), p.x, p.y, p.z, l.yaw));
        }
        Some(())
    });
    t.effect(&["(grant|give) [the] advancement %text% to %players%", "off:(revoke|take) [the] advancement %text% from %players%"], "Gives or takes an advancement of the game, such as `story/mine_diamond`.", "grant advancement \"story/mine_diamond\" to player", |c| {
        let name = plain(&c.text(0)?)?;
        let how = if c.tag("off") { "revoke" } else { "grant" };
        c.players(1).into_iter().for_each(|p| run_command(format!("advancement {how} {} only {name}", entity_uuid(p.into()))));
        Some(())
    });
    t.effect(&["(unlock|off:lock) [the] recipe[s] [(of|for)] %items% (of|for) %players%", "(unlock|off:lock) all recipes (of|for) %players%"], "Shows recipes in the recipe book of players, or hides them.", "unlock all recipes for player", |c| {
        let how = if c.tag("off") { "take" } else { "give" };
        let (names, who) = if c.pattern() == 1 { (vec!["*".to_owned()], 0) } else { (c.items(0).iter().map(|i| i.id().to_owned()).collect(), 1) };
        for p in c.players(who) {
            names.iter().for_each(|n| run_command(format!("recipe {how} {} {n}", entity_uuid(p.into()))));
        }
    });
    t.effect(&["(transfer|connect) %players% to [the] [server] %text% [(on|with) [the] port %-number%]"], "Sends players to another server. It must allow this: `accepts-transfers=true` on servers in Java.", "transfer player to \"lobby.example.com\"", |c| {
        let host = c.text(1)?;
        let (host, port) = host.rsplit_once(':').and_then(|(h, p)| Some((h, p.parse::<u16>().ok()?))).unwrap_or((&host, 25565));
        let port = c.int(2).unwrap_or(port.into()).clamp(1, 65535);
        let host = plain(host)?;
        c.players(0).into_iter().for_each(|p| run_command(format!("transfer \"{host}\" {port} {}", entity_uuid(p.into()))));
        Some(())
    });
    t.property("op[erator] level", "players", NUM, "How much an operator may do, from 1 to 4. It is 0 for everybody else.", "if op level of player >= 3:\n    send \"You may stop the server\"", |v, _| player(v).map(|p| p.op_level()));
    t.expression(&["[the] target[ed] (point|spot|location) of %players%", "%players%'[s] target[ed] (point|spot|location)"], LOC, Many::As(0), "The exact place someone looks at, up to 100 blocks away: on a block or on a mob.", "draw 20 flame particles at target point of player", |c| {
        c.players(0)
            .into_iter()
            .filter_map(|p| {
                let l = p.location();
                p.look(100.0, true).map(|h| Location { pos: h.pos, ..l })
            })
            .collect::<Vec<_>>()
    });
    t.expression(&["[the] target[ed] [block] (face|side) of %players%", "%players%'[s] target[ed] [block] (face|side)"], TEXT, Many::As(0), "Which side of a block someone looks at: up, down, north, south, west or east.", "if target block face of player is \"up\":\n    send \"That's the top\"", |c| c.players(0).into_iter().filter_map(|p| p.look(100.0, false)?.face).collect::<Vec<_>>());
}

fn bars(t: &mut Table) {
    t.group("Boss bars");
    let each = |c: &mut C, slot: usize, f: &dyn Fn(gourd_plugin::BossBar)| {
        for v in c.vals(slot) {
            if let Value::Bar(b) = v {
                f(b);
            }
        }
    };
    t.effect(&["(split|divide) [the] [boss[ ]bar] %bossbars% into %number% (part|segment)[s]"], "Lines divide the bar. The game can do 6, 10, 12 and 20 parts, the nearest is taken; 1 is a bar without lines.", "split {-bar} into 10 parts", move |c| {
        let n = c.num(1)?;
        let parts = if n < 2.0 { 0 } else { [6u8, 10, 12, 20].into_iter().min_by(|a, b| (f64::from(*a) - n).abs().total_cmp(&(f64::from(*b) - n).abs()))? };
        each(c, 0, &|b| _ = b.segments(parts));
        Some(())
    });
    t.effect(&["always show [the] [boss[ ]bar] %bossbars%", "stop showing [the] [boss[ ]bar] %bossbars%"], "Shows a bar to everyone, also to those who join later, or takes it away from all.", "always show {-bar}", move |c| {
        let off = c.pattern() == 1;
        each(c, 0, &|b| if off { b.hide_all() } else { _ = b.show_all() });
    });
}

fn worlds(t: &mut Table) {
    t.group("Worlds, time and weather");
    /// The world that is named, or the one of the player.
    fn border(c: &mut C, slot: usize) -> World {
        c.world(slot).or_else(|| c.ev_player().map(|p| p.world())).unwrap_or_else(overworld)
    }
    t.effect(&["set [the] (size|width) of [the] world border [(of|in) %-world%] to %number% [(over|in|within) %-timespan%]", "set [the] world border [(size|width)] [(of|in) %-world%] to %number% [(over|in|within) %-timespan%]"], "How many blocks the world border is wide, at once or slowly. It is the border of the player's world if you don't name one.", "set size of world border to 100 over 5 minutes", |c| {
        let (n, w) = (c.num(1)?.clamp(1.0, 59_999_968.0), border(c, 0));
        at(w, format!("worldborder set {n} {}t", c.ticks(2).unwrap_or(0)));
        Some(())
    });
    t.effect(&["(grow|widen|less:shrink) [the] world border [(of|in) %-world%] by %number% [block[s]] [(over|in|within) %-timespan%]"], "Makes the world border wider or narrower than it is now.", "shrink world border by 50 blocks over 1 minute", |c| {
        let (n, w) = (c.num(1)?, border(c, 0));
        at(w, format!("worldborder add {} {}t", if c.tag("less") { -n } else { n }, c.ticks(2).unwrap_or(0)));
        Some(())
    });
    t.effect(&["(center|centre|move) [the] world border (at|to|on) %location%"], "Where the middle of the world border is.", "center world border at player", |c| {
        let l = c.location(0)?;
        at(l.world, format!("worldborder center {:.2} {:.2}", l.pos.x, l.pos.z));
        Some(())
    });
    t.effect(&["(remove|reset) [the] world border [(of|in) %-world%]"], "As far away as it is in a new world.", "reset world border", |c| {
        let w = border(c, 0);
        at(w, "worldborder center 0 0".into());
        at(w, "worldborder set 59999968".into());
    });
    t.effect(&["(freeze|off:unfreeze) [the] (game|world|server)"], "Everything stands still, only players can move. Scripts go on, too.", "freeze the game", |c| run_command(if c.tag("off") { "tick unfreeze" } else { "tick freeze" }));
    t.effect(&["set [the] [game] tick rate to %number%", "off:reset [the] [game] tick rate"], "How fast the game runs: 20 is normal, 10 half as fast, 40 twice. Waiting times in scripts change with it.", "set tick rate to 10", |c| {
        let n = if c.tag("off") { 20.0 } else { c.num(0)?.clamp(1.0, 10_000.0) };
        run_command(format!("tick rate {n}"));
        Some(())
    });
    t.effect(&["keep [the] chunk[s] (of|at) %locations% loaded", "off:stop keeping [the] chunk[s] (of|at) %locations% loaded"], "The place goes on working while nobody is there, for farms and machines.", "keep the chunk at player loaded", |c| {
        let how = if c.tag("off") { "remove" } else { "add" };
        for l in c.locations(0) {
            let p = l.pos.block();
            at(l.world, format!("forceload {how} {} {}", p.x, p.z));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_for_commands() {
        assert!(ATTRIBUTES.iter().all(|a| gourd_data::id_of("attribute", a.1).is_some()));
        assert_eq!(plain("Story/Mine Diamond").as_deref(), Some("story/mine_diamond"));
        assert!(plain("a b; stop\n").is_none() && plain("").is_none() && plain("@a[x=1]").is_none());
    }
    #[test]
    fn dyes() {
        assert_eq!([0xFFFFFF, 0xFF5555, 0x55FF55, 0x000000, 0xF9801D].map(nearest_dye), [0, 14, 5, 15, 1]);
    }
}
