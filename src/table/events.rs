//! What scripts can react to. `server.rs` starts them.
use crate::syntax::{Source, Table};
use crate::types::*;
use crate::value::Value;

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
    t.event(&["[player] teleport[ing]"], Source::Teleport, "player:player, past location|old location:location, new location:location", "Someone was moved far in one moment. Gourd only shows this after it happened.", "on teleport:\n    play sound \"entity.enderman.teleport\" to player");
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
    t.event(&["[player] game[ ]mode change [to %-gamemodes%]"], Source::GameMode, "player:player, gamemode|new gamemode:gamemode, past gamemode|old gamemode:gamemode", "The game mode of someone changed.", "on gamemode change to creative:\n    broadcast \"%player% can build now\"").filter(|c| c.fits(0, "gamemode"));
    t.event(&["[player] level (change|up:up|down:down)"], Source::Level, "player:player, new level|level:number, old level|past level:number", "The experience level of someone changed.", "on level up:\n    send \"&aLevel %new level%!\"").filter(|c| {
        let (new, old) = (c.ev("new level").and_then(|v| v.num()), c.ev("old level").and_then(|v| v.num()));
        !(c.tag("up") && new <= old || c.tag("down") && new >= old)
    });
    t.event(&["[player] (food|hunger) (level|met(er|re)|bar) chang(e|ing)"], Source::Food, "player:player, new food level:number, old food level:number", "Someone eats or gets hungry. Cancelling puts the food back.", "on food level change:\n    cancel event").cancellable();
    t.event(&["[player] world chang(e|ing)", "[player] chang(e|ing) world[s]"], Source::WorldChange, "player:player, past world|old world:world, new world:world", "Someone came into another world.", "on world change:\n    send \"You are in %player's world% now\"");

    t.group("Clicks, blocks and items");
    t.event(
        &[
            "[(right:right|left:left)[(-| )]][mouse[(-| )]]click[ing] [on %-entitytypes/items%] [(with|using|holding) %-items%]",
            "[(right:right|left:left)[(-| )]][mouse[(-| )]]click[ing] (with|using|holding) %items% on %entitytypes/items%",
        ],
        Source::Click,
        "player:player, block|clicked block|target block:block, entity|clicked entity|target entity:entity, item|player's tool:item, click type:click type",
        "Someone clicks on a block, a mob or into the air. A left click on a mob is an attack, see `on damage`.",
        "on right click with stick:\n    if player's tool is named \"&dMagic wand\":\n        strike lightning at player's target block",
    )
    .cancellable()
    .filter(|c| {
        let (on, with) = if c.pattern() == 0 { (0, 1) } else { (1, 0) };
        let left = c.ev("left").is_some();
        !(c.tag("right") && left || c.tag("left") && !left) && (!c.has(on) || c.fits(on, "block") || c.fits(on, "entity")) && c.fits(with, "item")
    });
    t.event(&["[block] (break[ing]|min(e|ing)) [[of] %-items%]"], Source::BlockBreak, "player:player, block|broken block|mined block:block", "Someone breaks a block.", "on break of diamond ore:\n    broadcast \"%player% found diamonds!\"").cancellable().filter(|c| c.fits(0, "block"));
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
    t.event(&["[player] inventory clos(e|ing)", "[player] clos(e|ing) [of] [an] inventory"], Source::InventoryClose, "player:player, inventory:inventory", "Someone closes a menu of a script.", "on inventory close:\n    send \"Bye\"");
    t.event(&["[player] inventory open[ed|ing]", "[player] open[ing] [of] [an] inventory"], Source::InventoryOpen, "player:player, inventory:inventory", "A menu of a script opens.", "on inventory open:\n    play sound \"block.chest.open\" to player");
    t.event(&["[player] ((eat|drink)[ing]|consum(e|ing)) [[of] %-items%]"], Source::Consume, "player:player, item|consumed item:item", "Someone finishes eating or drinking.", "on consume of golden apple:\n    broadcast \"%player% feels strong\"").cancellable().filter(|c| c.fits(0, "item"));
    t.event(&["[player] (arm swing[ing]|swing[ing] arm|swing[ing])"], Source::Swing, "player:player, item:item", "Any left click, also into the air.", "on arm swing:\n    send action bar \"Swoosh\" to player");

    t.group("Mobs and fights");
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
    t.event(&["weather change [to %-weathertypes%]"], Source::Weather, "weather|new weather:weather type, world:world", "The weather changed.", "on weather change to rain:\n    broadcast \"It rains\"").filter(|c| c.fits(0, "weather"));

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

    t.group("Events");
    t.control(&["(cancel:cancel|uncancel) [the] event"], "Stops what is about to happen, or allows it again. Not every event can be cancelled.", "on break:\n    if player isn't op:\n        cancel event", crate::syntax::Effect::Run(Box::new(|c| c.run.event.cancelled.set(c.tag("cancel")))));
    t.condition(&["[the] event {is} cancel[l]ed"], "Did a script cancel it before?", "if event is cancelled:\n    stop", |c| c.run.event.cancelled.get());
    t.effect(&["(cancel|clear|delete) [the] (drops|items) [of [the] [event-]block]"], "The broken block drops nothing.", "on break of stone:\n    cancel drops", |c| c.run.event.set("no drops", [Value::Bool(true)].into_iter().collect()));
    t.effect(&["(cancel|clear|delete) [the] (drops|items) of [the] (victim|dead|mob|entity|player)", "drop nothing"], "Someone who dies leaves nothing behind.", "on death of zombie:\n    drop nothing", |c| c.run.event.set("no drops", [Value::Bool(true)].into_iter().collect()));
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
    let function = events.pop();
    let command = events.pop();
    t.in_function = function.map(|e| &*Box::leak(Box::new(e)));
    t.command = command.map(|e| &*Box::leak(Box::new(e)));
}
