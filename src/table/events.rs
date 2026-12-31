//! What scripts can react to. `server.rs` starts them.
use crate::run::{C, Expr};
use crate::syntax::{Many, Mode, Source, Table};
use crate::types::*;
use crate::value::Value;

/// Which argument of a command is meant.
fn argument(c: &C) -> Option<usize> {
    let e = c.expr(0)?;
    if let Expr::Arg(n, ..) = *e {
        return Some(n);
    }
    crate::run::complain(format!("{}: only arguments such as arg-1 have suggestions", c.run.place()));
    None
}

pub fn rows(t: &mut Table) {
    t.group("Players");
    t.event(&["[player] first (join|login)[ing]"], Source::FirstJoin, "player:player, join message|message:text=", "Someone joins for the first time.", "on first join:\n    broadcast \"Welcome %player%!\"");
    t.event(&["[player] (join|login|logging in)[ing]"], Source::Join, "player:player, join message|message:text=", "Someone joins.", "on join:\n    set join message to \"&a+ %player%\"");
    t.event(&["[player] (quit[ting]|disconnect[ing]|log[ ]out|logging out|leav(e|ing))"], Source::Quit, "player:player, quit message|leave message|message:text=", "Someone leaves.", "on quit:\n    set quit message to \"&c- %player%\"");
    t.event(
        &["[player] chat[ting]"],
        Source::Chat,
        "player:player, message|chat message:text=, chat format|message format|format:text=, recipients|chat recipients:players=",
        "Someone writes in chat. In `chat format`, `{player}` and `{message}` stand for the name and the text; `%player%` and `%message%` work too.",
        "on chat:\n    set chat format to \"&7%player%: &f%message%\"",
    )
    .cancellable();
    t.event(
        &["command [%-texts%]"],
        Source::Command,
        "player|sender|command sender|command-sender|executor:player, command|label|command label:text, full command|complete command|whole command:text, arguments|args|command arguments:text",
        "Someone uses a command, also one that isn't from a script.",
        "on command \"/plugins\":\n    cancel event",
    )
    .cancellable()
    .filter(|c| {
        let used = c.ev("command").map(|v| v.show().to_lowercase());
        let all = c.ev("full command").map(|v| v.show().to_lowercase()).unwrap_or_default();
        !c.has(0)
            || c.texts(0).iter().any(|t| {
                let t = t.trim_start_matches('/').to_lowercase();
                used.as_deref() == Some(&t) || all == t || all.starts_with(&format!("{t} "))
            })
    });
    t.event(&["[player] respawn[ing]"], Source::Respawn, "player:player, respawn location|respawn point|location:location=", "Someone presses the respawn button.", "on respawn:\n    set respawn location to {spawn}");
    t.event(&["(step[ping] on|tripping) [a] (pressure plate|button|trip[wire])", "[a] (pressure plate|trip[wire]) (step|press|trip)[ping|ing]"], Source::StepOn, "entity:entity, player:player, block:block", "Someone or a mob steps on a pressure plate or tripwire.", "on stepping on a pressure plate:\n    send \"Click\" to player").cancellable();
    t.event(
        &["(walk[ing]|step[ping]) (on|over) %items%"],
        Source::Move,
        "player:player, past location|old location:location, new location:location, block:block",
        "Someone comes onto a block of a kind.",
        "on walking on gold block:\n    push player upwards with speed 1",
    )
    .cancellable()
    .filter(|c| c.ev("new block").is_some() && c.fits(0, "block"));
    t.event(
        &["[a] player (rotate:(turn[ing] around|rotat(e|ing))|any:((mov(e|ing)|walk[ing]|step[ping]) or (turn[ing] around|rotat(e|ing)))|mov(e|ing)|walk[ing]|step[ping])", "any move"],
        Source::Move,
        "player:player, past location|old location:location, new location:location, block:block",
        "Someone moves. This happens very often, so check the rarest thing first.",
        "on player move:\n    if block below player is ice:\n        send action bar \"Careful!\" to player",
    )
    .cancellable()
    .filter(|c| c.tag("any") || c.pattern() == 1 || c.ev("turned").is_some() == c.tag("rotate"));
    t.event(&["[player] teleport[ing]"], Source::Teleport, "player:player, past location|old location:location, new location:location=", "Someone is moved somewhere else, by a command, a portal, an ender pearl or a script.", "on teleport:\n    play sound \"entity.enderman.teleport\" to player").cancellable();
    t.event(&["[player] jump[ing]"], Source::Jump, "player:player", "Someone jumps.", "on jump:\n    chance of 1%:\n        send \"Boing\"");
    t.event(&["[player] toggl(e|ing) sneak", "[player] sneak toggl(e|ing)", "[player] sneak[ing]"], Source::Sneak, "player:player, sneaking:boolean", "Someone starts or stops sneaking.", "on sneak toggle:\n    if player is sneaking:\n        send \"Shh\"");
    t.event(&["[player] toggl(e|ing) sprint", "[player] sprint toggl(e|ing)", "[player] sprint[ing]"], Source::Sprint, "player:player, sprinting:boolean", "Someone starts or stops running.", "on sprint toggle:\n    send \"Run\"");
    t.event(&["[player] toggl(e|ing) flight", "[player] (flight|fly) toggl(e|ing)"], Source::Flight, "player:player, flying:boolean", "Someone starts or stops flying.", "on flight toggle:\n    cancel event\n    push player forwards with speed 2").cancellable();
    t.event(
        &["[player['s]] (tool|item held|held item) change", "[player['s]] hotbar slot change"],
        Source::Held,
        "player:player, new slot|hotbar slot:slot, item|new item:item",
        "Someone selects another hotbar slot.",
        "on tool change:\n    send action bar \"%player's tool%\" to player",
    );
    t.event(&["[player] game[ ]mode change [to %-gamemodes%]"], Source::GameMode, "player:player, gamemode|new gamemode:gamemode, past gamemode|old gamemode:gamemode", "The game mode of someone changes.", "on gamemode change to creative:\n    broadcast \"%player% can build now\"").cancellable().filter(|c| c.fits(0, "gamemode"));
    t.event(&["[player] level (change|up:up|down:down)"], Source::Level, "player:player, new level|level:number, old level|past level:number", "The experience level of someone changed.", "on level up:\n    send \"&aLevel %new level%!\"").filter(|c| {
        let (new, old) = (c.ev("new level").and_then(|v| v.num()), c.ev("old level").and_then(|v| v.num()));
        !(c.tag("up") && new <= old || c.tag("down") && new >= old)
    });
    t.event(&["[player] (food|hunger) (level|met(er|re)|bar) chang(e|ing)"], Source::Food, "player:player, new food level|food level:number=, old food level:number", "Someone eats or gets hungry.", "on food level change:\n    cancel event").cancellable();
    t.event(&["[player] (level progress|[e]xp|experience) (change|update|increase|gain)", "[player] (gain|receive)[ing] (experience|xp)"], Source::GainXp, "player:player, experience|event-experience|xp|gained experience:number=", "Someone gets experience points.", "on xp change:\n    set event-experience to event-experience * 2").cancellable();
    t.event(&["bed enter[ing]", "[player] enter[ing] [a] bed"], Source::EnterBed, "player:player, block|bed:block", "Someone goes to bed.", "on bed enter:\n    cancel event\n    send \"No time to sleep\" to player").cancellable();
    t.event(&["bed leav(e|ing)", "[player] leav(e|ing) [a] bed"], Source::LeaveBed, "player:player", "Someone gets up.", "on bed leave:\n    send \"Good morning\" to player");
    t.event(
        &["tab complet(e|ion|ing) [(of|for) %-texts%]"],
        Source::TabComplete,
        "player:player, command:text, full input|buffer:text, current input:text, tab completions|completions|suggestions:texts=",
        "Someone types a command of a script and needs suggestions. Better use `suggestions:` in the command.",
        "on tab complete of \"/pay\":\n    remove \"%player%\" from tab completions",
    )
    .cancellable()
    .filter(|c| {
        let name = c.ev("command").map(|v| v.show().to_string()).unwrap_or_default();
        !c.has(0) || c.texts(0).iter().any(|t| t.trim_start_matches('/').eq_ignore_ascii_case(&name))
    });
    t.event(&["[player] advancement [complete|earn|made] [%-texts%]"], Source::Advancement, "player:player, advancement:text", "Someone made an advancement.", "on advancement \"story/mine_diamond\":\n    give player 5 gold ingots").filter(|c| {
        let made = c.ev("advancement").map(|v| v.show().to_string()).unwrap_or_default();
        !c.has(0) || c.texts(0).iter().any(|t| t.trim_start_matches("minecraft:") == made.trim_start_matches("minecraft:"))
    });
    t.event(&["[player] world chang(e|ing)", "[player] chang(e|ing) world[s]"], Source::WorldChange, "player:player, past world|old world:world, new world:world", "Someone came into another world.", "on world change:\n    send \"You are in %player's world% now\"");

    t.event(
        &["[player] (enter[ing]|out:(leav(e|ing)|exit[ing])) [the] (area|region) (between|from) %location% (and|to) %location%", "[player] (enter[ing]|out:(leav(e|ing)|exit[ing])) [the] (area|region) within %number% (block|meter|metre)[s] (of|around) %location%"],
        Source::Move,
        "player:player, past location|old location:location, new location:location",
        "Someone walks into a box with two corners, or near a place, or out of it. If the event is cancelled they stay where they were. Teleporting doesn't count.",
        "on entering the area between {arena::1} and {arena::2}:\n    send title \"&cArena\" to player",
    )
    .cancellable()
    .filter(|c| {
        let mut inside = |name: &str| {
            let l = c.ev(name)?.location()?;
            if c.pattern() == 0 {
                let (a, b) = (c.location(0)?, c.location(1)?);
                return Some(l.world == a.world && a.world == b.world && l.pos.block().is_between(a.pos.block(), b.pos.block()));
            }
            let (r, at) = (c.num(0)?, c.location(1)?);
            Some(l.world == at.world && l.pos.distance(at.pos) <= r)
        };
        // the place may not be set yet
        let (Some(old), Some(new)) = (inside("past location"), inside("new location")) else { return false };
        old != new && new != c.tag("out")
    });
    t.event(&["[player] (enter[ing] [a] [new]|chang(e|ing)) chunk[s]"], Source::Move, "player:player, past location|old location:location, new location:location", "Someone walks into another chunk, 16 by 16 blocks.", "on entering a new chunk:\n    send action bar \"%chunk id of player%\" to player").cancellable().filter(|c| {
        let chunk = |name| c.ev(name)?.location().map(|l| (l.pos.block().x >> 4, l.pos.block().z >> 4));
        chunk("past location") != chunk("new location")
    });

    t.group("Clicks, blocks and items");
    t.event(
        &[
            "[(right:right|left:left)[(-| )]][mouse[(-| )]]click[ing] [on %-entitytypes/items%] [(with|using|holding) %-items%]",
            "[(right:right|left:left)[(-| )]][mouse[(-| )]]click[ing] (with|using|holding) %items% on %entitytypes/items%",
        ],
        Source::Click,
        "player:player, block|clicked block|target block:block, entity|clicked entity|target entity:entity, item:item, click type:click type",
        "Someone clicks on a block, a mob or into the air. A left click on a mob is an attack, see `on damage`.",
        "on right click with stick:\n    if player's tool is named \"&dMagic wand\":\n        strike lightning at player's target block",
    )
    .cancellable()
    .filter(|c| {
        let (on, with) = if c.pattern() == 0 { (0, 1) } else { (1, 0) };
        let left = c.ev("left").is_some();
        !(c.tag("right") && left || c.tag("left") && !left) && (!c.has(on) || c.fits(on, "block") || c.fits(on, "entity")) && c.fits(with, "item")
    });
    t.event(&["[block] (break[ing]|min(e|ing)) [[of] %-items%]"], Source::BlockBreak, "player:player, block|broken block|mined block:block, drops:items=, dropped experience|experience|xp|event-experience:number=", "Someone breaks a block. `drops` and `experience` are what comes out of it; both can be changed.", "on break of diamond ore:\n    broadcast \"%player% found diamonds!\"").cancellable().filter(|c| c.fits(0, "block"));
    t.event(&["[block] (plac(e|ing)|build[ing]) [[of] %-items%]"], Source::BlockPlace, "player:player, block|placed block:block", "Someone places a block.", "on place of tnt:\n    cancel event\n    send \"&cNo TNT here\"").cancellable().filter(|c| c.fits(0, "block"));
    t.event(&["[block] damag(e|ing) [of] %items%", "block (damag(e|ing)|hit[ting])", "(start|begin) (break|min)ing"], Source::HitBlock, "player:player, block|damaged block:block, item:item", "Someone begins to break a block.", "on block damage:\n    if block is bedrock:\n        send \"No way\"").cancellable().filter(|c| c.pattern() > 0 || c.fits(0, "block"));
    t.event(&["[player] drop[ping] [[of] %-items%]"], Source::Drop, "player:player, item|dropped item:item", "Someone throws an item away.", "on drop of diamond:\n    cancel event").cancellable().filter(|c| c.fits(0, "item"));
    t.event(&["[player] (pick[ ]up|picking up) [[of] %-items%]"], Source::Pickup, "player:player, item|picked up item:item", "Someone picks up an item.", "on pickup of diamond:\n    send \"Shiny\"").cancellable().filter(|c| c.fits(0, "item"));
    t.event(
        &["[player] inventory[(-| )]click[ing] [[(at|on)] %-items%]", "[player] menu click[ing]"],
        Source::InventoryClick,
        "player:player, inventory|clicked inventory|current inventory|menu:inventory, slot|clicked slot:slot, clicked slot number|slot number|clicked index|clicked slot index:number, item|clicked item|current item:item, click type|click action|inventory action:click type",
        "Someone clicks a slot. The items of menus from scripts stay where they are anyway.",
        "on inventory click:\n    if name of event-inventory is \"&8Shop\":\n        if clicked slot number is 13:\n            send \"Bought\"",
    )
    .cancellable()
    .filter(|c| c.fits(0, "item"));
    t.event(&["[player] inventory clos(e|ing)", "[player] clos(e|ing) [of] [an] inventory"], Source::InventoryClose, "player:player, inventory:inventory, block:block, entity:entity", "Someone closes a chest or a menu of a script. `event-entity` is the minecart, boat or animal it belongs to.", "on inventory close:\n    send \"Bye\"");
    t.event(&["[player] inventory open[ed|ing]", "[player] open[ing] [of] [an] inventory"], Source::InventoryOpen, "player:player, inventory:inventory, block:block, entity:entity", "Someone opens a chest, a furnace and so on, or a menu of a script. `event-block` is the chest, `event-entity` the minecart, boat or animal with a chest.", "on inventory open:\n    if event-block is an ender chest:\n        cancel event").cancellable();
    t.event(&["[player] ((eat|drink)[ing]|consum(e|ing)) [[of] %-items%]"], Source::Consume, "player:player, item|consumed item:item", "Someone finishes eating or drinking.", "on consume of golden apple:\n    broadcast \"%player% feels strong\"").cancellable().filter(|c| c.fits(0, "item"));
    t.event(&["[player] (arm swing[ing]|swing[ing] arm|swing[ing])"], Source::Swing, "player:player, item:item", "Any left click, also into the air.", "on arm swing:\n    send action bar \"Swoosh\" to player");

    t.event(&["swap[ping of] [(hand|held)] item[s]", "[player] swap[ping] [of] hand[s] [item[s]]"], Source::SwapHands, "player:player, item|hand item|main hand item:item, off hand item:item", "Someone presses the key that swaps the items of both hands. Good as a key for menus. `item` is what they hold now.", "on swap hand items:\n    cancel event\n    send \"No\" to player").cancellable();
    t.event(
        &["sign (chang[e]|edit)[ing]", "[player] (chang[e]|edit)[ing] [a] sign"],
        Source::SignEdit,
        "player:player, block|sign:block, front:boolean, line 1|1st line|first line:text=, line 2|2nd line|second line:text=, line 3|3rd line|third line:text=, line 4|4th line|fourth line:text=",
        "Someone wrote on a sign. The lines can be changed.",
        "on sign change:\n    if line 1 is \"[shop]\":\n        set line 1 to \"&2[Shop]\"\n        set line 4 to \"&8%player%\"",
    )
    .cancellable();
    t.event(&["[player] craft[ing] [[of] %-items%]"], Source::Craft, "player:player, item|crafted item:item", "Someone took something out of a crafting table or their own crafting slots.", "on craft of diamond sword:\n    broadcast \"%player% is armed\"").filter(|c| c.fits(0, "item"));
    t.event(&["[item] enchant[ing]"], Source::Enchant, "player|enchanter:player, item|enchanted item|enchant item:item, enchantment cost|enchanting cost:number", "Someone enchanted an item at an enchanting table.", "on enchant:\n    send \"Magic!\" to player");
    t.event(&["[player] tool break[ing]", "[player] break[ing] (a|the|) tool"], Source::ToolBreak, "player:player, item|tool:item", "The tool of someone broke.", "on tool break:\n    send \"Make a new one\" to player");
    t.event(&["bucket fill[ing]", "[player] fill[ing] [a] bucket", "bucket empty[ing]", "[player] empty[ing] [a] bucket"], Source::Bucket, "player:player, block:block, item|bucket:item, fill:boolean", "Someone takes up water, lava and so on, or pours it out.", "on bucket empty:\n    if event-item is lava bucket:\n        cancel event").cancellable().filter(|c| c.ev("fill").is_some() == (c.pattern() < 2));
    t.event(&["(item spawn[ing]|spawn[ing] of item) [[of] %-items%]"], Source::ItemSpawn, "entity|dropped item:entity, item:item", "An item comes to lie on the ground.", "on item spawn of rotten flesh:\n    cancel event").cancellable().filter(|c| c.fits(0, "item"));
    t.event(&["[player] (fish[ing]|fish[ing] catch|fish caught) [[of] %-items%]"], Source::Fish, "player:player, item|caught item|fish:item", "Someone catches something with a fishing rod.", "on fishing:\n    send \"A %event-item%!\" to player").cancellable().filter(|c| c.fits(0, "item"));
    t.event(&["[block] (burn[ing])  [[of] %-items%]"], Source::BlockBurn, "block:block", "Fire destroys a block.", "on burn of oak log:\n    cancel event").cancellable().filter(|c| c.fits(0, "block"));
    t.event(&["[block] ignit(e|ion|ing)"], Source::Ignite, "block:block, player:player", "Fire begins somewhere; `block` is where the fire will be.", "on ignition:\n    cancel event").cancellable();
    t.event(&["(grow[th]|growing) [of %-items%]"], Source::Grow, "block:block", "A plant or tree grows. The block is still as it was before.", "on grow of wheat:\n    chance of 50%:\n        cancel event").cancellable().filter(|c| c.fits(0, "block"));
    t.event(&["leaves decay[ing]"], Source::LeavesDecay, "block:block", "Leaves without a tree fall off.", "on leaves decay:\n    cancel event").cancellable();

    t.group("Mobs and fights");
    t.event(&["heal[ing] [of %-entitytypes%] [by <.+>]"], Source::Heal, "entity|healed entity:entity, heal amount|health amount|healing amount:number=", "Someone or a mob gets health back, in hearts.", "on healing of player:\n    set heal amount to 1").cancellable().filter(|c| c.fits(0, "entity"));
    t.event(&["[projectile] (shoot|launch)[ing] [[of] %-entitytypes%]"], Source::Shoot, "projectile|entity:entity, shooter|attacker:entity", "An arrow, snowball, potion and so on flies off.", "on shoot:\n    if projectile is an arrow:\n        ignite projectile").cancellable().filter(|c| c.fits(0, "projectile"));
    t.event(&["[entity] target[ing] [[by] %-entitytypes%]"], Source::Target, "entity|attacker|mob:entity, target|victim|targeted entity:entity", "A mob decides to attack someone.", "on target:\n    if target is op:\n        cancel event").cancellable().filter(|c| c.fits(0, "entity"));
    t.event(&["[entity] tam(e|ing) [of %-entitytypes%]"], Source::Tame, "player|tamer:player, entity:entity", "Someone tames an animal.", "on tame:\n    send \"A friend!\" to player").cancellable().filter(|c| c.fits(0, "entity"));
    t.event(&["vehicle enter", "enter[ing] [a] vehicle", "mount[ing]"], Source::Mount, "entity|rider:entity, player:player, vehicle:entity", "Someone gets on a horse, boat, minecart and so on.", "on vehicle enter:\n    send \"Hold tight\" to event-entity").cancellable();
    t.event(&["vehicle exit", "exit[ing] [a] vehicle", "dismount[ing]"], Source::Dismount, "entity|rider:entity, player:player, vehicle:entity", "Someone gets off again. The key can be stopped with `cancel event`.", "on dismount:\n    if vehicle is a boat:\n        cancel event").cancellable();
    t.event(&["vehicle move", "[player] rid(e|ing)"], Source::RideMove, "player:player, vehicle|entity:entity, past location|old location:location, new location:location", "Someone moves with a horse, boat and so on. This happens very often.", "on vehicle move:\n    if block below vehicle is ice:\n        make player dismount").cancellable();
    t.event(&["lightning [strike]"], Source::Lightning, "location:location", "Lightning strikes.", "on lightning strike:\n    cancel event").cancellable();
    t.event(
        &["damag(e|ing) [of %-entitytypes%] [by %-entitytypes/items%]"],
        Source::Damage,
        "victim|damaged entity|entity:entity, attacker|damager:entity, damage|final damage|original damage:number=, damage cause|cause:damage cause, projectile:entity",
        "Someone loses health. The damage is in hearts.",
        "on damage of player:\n    if damage cause is fall:\n        cancel event",
    )
    .cancellable()
    .filter(|c| c.fits(0, "victim") && c.fits(1, "attacker"));
    t.event(
        &["death [of %-entitytypes%]"],
        Source::Death,
        "victim|entity:entity, attacker|killer:entity, death message:text=, damage cause|cause:damage cause, drops:items=",
        "Someone or a mob died.",
        "on death of player:\n    if attacker is a player:\n        add 1 to {kills::%attacker%}",
    )
    .filter(|c| c.fits(0, "victim"));
    t.event(
        &["[player] kill[ing] [[of] %-entitytypes%]"],
        Source::Death,
        "player|killer|attacker:player, victim|entity:entity, death message:text=, damage cause|cause:damage cause, drops:items=",
        "A player killed a mob or another player.",
        "on kill of zombie:\n    add 5 to player's balance",
    )
    // others die without a killer, or by a mob
    .filter(|c| matches!(c.ev("player"), Some(crate::value::Value::Player(_))) && c.fits(0, "victim"));
    t.event(&["[mob] spawn[ing] [of %-entitytypes%]"], Source::Spawn, "entity|mob:entity", "A mob appears.", "on spawn of phantom:\n    cancel event").cancellable().filter(|c| c.fits(0, "entity"));
    t.event(&["projectile hit", "[(on|of)] %*entitytypes% (hit|land)[ing]"], Source::ProjectileHit, "projectile|entity:entity, shooter|attacker:entity, victim|hit entity|target:entity, hit location:location, hit block:block", "An arrow, snowball and so on hits something.", "on projectile hit:\n    if projectile is a snowball:\n        create explosion of force 2 at projectile").filter(|c| c.pattern() == 0 || c.fits(0, "projectile"));
    t.event(&["explo(d(e|ing)|sion) [of [a[n]] %-entitytypes%]", "entity explo(d(e|ing)|sion)"], Source::Explode, "entity:entity, explosion location:location, explosion power|explosion force|power:number=", "Something is about to explode.", "on explode:\n    cancel event").cancellable().filter(|c| c.fits(0, "entity"));

    t.group("Server and time");
    t.event(&["[script] (load|init|enabl)(e|ing|)"], Source::Load, "", "This script was just loaded, also after a reload.", "on load:\n    set {-game} to false");
    t.event(&["[script] (unload|stop|disabl)(e|ing|ping|)"], Source::Unload, "", "This script is about to be reloaded or turned off, or the server stops.", "on unload:\n    broadcast \"Back soon\"");
    t.event(&["(server|skript) (start|load|enabl)(e|ing|)"], Source::ServerStart, "", "The server has started.", "on server start:\n    set {started} to now");
    t.event(&["(server|skript) (stop|unload|disabl)(e|ing|ping|)"], Source::ServerStop, "", "The server stops.", "on server stop:\n    log \"Good night\"");
    t.event(&["every [real] %timespan% [in [world[s]] %-worlds%]"], Source::Every, "world:world", "Again and again.", "every 5 minutes:\n    broadcast \"&eDon't forget to vote!\"");
    t.event(&["at %time% real:(in real time|real time|(of|on) [the] server clock)", "at %time% [in [world[s]] %-worlds%]"], Source::At, "world:world", "At a time of day in the game, or in real life with `real time`.", "at 18:00:\n    broadcast \"The sun goes down\"");
    t.event(&["weather change [to %-weathertypes%]"], Source::Weather, "new weather:weather type, world:world", "The weather changes.", "on weather change to rain:\n    broadcast \"It rains\"").cancellable().filter(|c| c.fits(0, "new weather"));

    // not for the guide: what commands and functions know
    t.group("");
    t.event(
        &["the command itself"],
        Source::None,
        "sender|command sender|command-sender|commandsender|executor|the sender:player/console, player:player, command:text, label:text, remaining time|remaining cooldown:timespan, elapsed time:timespan, cooldown time|cooldown:timespan",
        "",
        "",
    );
    t.event(&["the function itself"], Source::None, "", "", "");
    t.event(
        &["the suggestions of a command"],
        Source::None,
        "sender|command sender|command-sender|commandsender|executor|the sender:player/console, player:player, command|label:text, full input|full command|input:text, current input|current argument:text",
        "",
        "",
    );

    t.group("Events");
    t.control(&["(cancel:cancel|uncancel) [the] event"], "Stops what is about to happen, or allows it again. Not every event can be cancelled.", "on break:\n    if player isn't op:\n        cancel event", crate::syntax::Effect::Run(Box::new(|c| c.run.event.cancelled.set(c.tag("cancel")))));
    t.expression(
        &["[the] [command] (suggestions|tab completions) (of|for) %objects%", "%objects%'[s] [command] (suggestions|tab completions)"],
        TEXT,
        Many::Many,
        "What Tab shows for an argument of a command, below `suggestions:`. The arguments before it are known there already. Without this, suggestions fit the type of the argument.",
        "command /warp <text>:\n    suggestions:\n        set suggestions of arg-1 to \"spawn\", \"shop\" and \"arena\"\n    trigger:\n        send \"Off to %arg-1%\"",
        |c| {
            let Some(n) = argument(c) else { return vec![] };
            c.run.event.suggestions.borrow().iter().find(|s| s.0 == n).map(|s| s.1.clone()).unwrap_or_default()
        },
    )
    .changed(TEXT, |c, mode, new| {
        let Some(n) = argument(c) else { return };
        let mut all = c.run.event.suggestions.borrow_mut();
        let at = all.iter().position(|s| s.0 == n);
        if mode == Mode::Reset {
            at.map(|i| all.remove(i));
            return;
        }
        let at = at.unwrap_or_else(|| {
            all.push((n, vec![]));
            all.len() - 1
        });
        let list = &mut all[at].1;
        let new = new.iter().map(|v| crate::text::uncolored(&v.show())).filter(|t| !t.is_empty());
        match mode {
            Mode::Set => *list = new.take(1000).collect(),
            Mode::Add => list.extend(new.take(1000)),
            Mode::Delete => list.clear(),
            _ => new.for_each(|n| list.retain(|l| !l.eq_ignore_ascii_case(&n))),
        }
    });
    t.condition(&["[the] event {is} cancel[l]ed"], "Did a script cancel it before?", "if event is cancelled:\n    stop", |c| c.run.event.cancelled.get());
    t.effect(
        &["(cancel|clear|delete) [the] drops [of (items:items|xp:([e]xp|experience[s]))]", "(cancel|clear|delete) [the] (items:item|xp:([e]xp|experience)) drops", "(cancel|clear|delete) [the] (drops|items) of [the] [event-](block|victim|dead|mob|entity|player)", "drop nothing"],
        "A broken block or someone who dies leaves nothing behind.",
        "on death of zombie:\n    drop nothing",
        |c| {
            let breaks = c.run.event.def.source == Source::BlockBreak;
            if !c.tag("xp") {
                c.run.event.set("drops", Default::default());
            }
            if breaks && !c.tag("items") {
                c.run.event.set("dropped experience", Default::default());
            } else if !breaks && !c.tag("items") && !c.tag("xp") {
                c.run.event.set("no drops", [Value::Bool(true)].into_iter().collect());
            }
        },
    );
    t.effect(&["(keep [the] inventory|set keep inventory to true)", "keep [the] (items|drops|experience[s]|xp)", "keep [the] (inventory|items|drops) and [the] (experience[s]|xp)"], "A player who dies keeps items and experience.", "on death of player:\n    keep inventory", |c| c.run.event.set("keep", [Value::Bool(true)].into_iter().collect()));
    t.effect(&["(hide|clear|delete) [the] (join|quit|leave|death) message"], "Nobody sees the message.", "on join:\n    clear join message", |c| {
        for n in ["join message", "quit message", "death message"] {
            c.run.event.set(n, Default::default());
        }
    });
    t.expression(&["[the] index of %slots%", "%slots%'[s] index"], NUM, crate::syntax::Many::As(0), "The number of a slot.", "if index of event-slot is 13:\n    send \"Middle\"", |c| {
        c.vals(0).iter().filter_map(|v| if let Value::Slot(_, n) = v { Some(*n) } else { None }).collect::<Vec<_>>()
    });
    let events = &mut t.events;
    let suggestions = events.pop();
    let function = events.pop();
    let command = events.pop();
    t.in_function = function.map(|e| &*Box::leak(Box::new(e)));
    t.suggestions = suggestions.map(|e| &*Box::leak(Box::new(e)));
    t.command = command.map(|e| &*Box::leak(Box::new(e)));
}
