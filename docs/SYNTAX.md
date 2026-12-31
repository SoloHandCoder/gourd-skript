# Everything you can write in a script

This page has two parts: a short course, and a list of everything there is. The list is made from the plugin itself, so it is
always complete.

- [Your first script](#your-first-script)
- [How scripts are built](#how-scripts-are-built)
- [Variables](#variables-in-short)
- [Commands](#commands)
- [Functions](#functions)
- [Options](#options)
- [Finding mistakes](#finding-mistakes)
- [How to read the list](#how-to-read-the-list)
- [Events](#events)
- [Variables](#variables)
- [Lists](#lists)
- [Numbers and chance](#numbers-and-chance)
- [Clickable text](#clickable-text)
- [Items](#items)
- [Text](#text)
- [If, loops and waiting](#if-loops-and-waiting)
- [Events](#events)
- [Queues and functions by name](#queues-and-functions-by-name)
- [Chat, titles and sounds](#chat-titles-and-sounds)
- [Side board and tab list](#side-board-and-tab-list)
- [Boss bars](#boss-bars)
- [Hidden players](#hidden-players)
- [Players](#players)
- [Permissions, kick and ban](#permissions-kick-and-ban)
- [Mobs and health](#mobs-and-health)
- [Moving and teleporting](#moving-and-teleporting)
- [Tags](#tags)
- [Inventories and menus](#inventories-and-menus)
- [Blocks](#blocks)
- [Signs](#signs)
- [Worlds, time and weather](#worlds-time-and-weather)
- [Explosions, lightning and particles](#explosions-lightning-and-particles)
- [Vectors](#vectors)
- [Cooldowns](#cooldowns)
- [Shapes](#shapes)
- [Time and dates](#time-and-dates)
- [Places and directions](#places-and-directions)
- [Comparing](#comparing)
- [Functions that are always there](#functions-that-are-always-there)

## Your first script

Make a file `plugins/skript/hello.sk` with a text editor and put this into it:

```skript
on join:
	send "&aWelcome, %player%!" to player
	give player 3 cookies
```

Then type `/skript reload hello` in the game. When you join again, you get a message and three cookies.

What it means: `on join:` is an **event**. The lines below it, moved to the right with the Tab key, happen each time someone
joins, from top to bottom. `&a` makes the text green, and `%player%` is replaced with the name.

## How scripts are built

Lines that belong to a line stand below it, one Tab (or always the same number of spaces) further to the right. A line with
others below it ends with a colon.

```skript
# Everything after a # is a comment, for people who read the script.
on break of diamond ore:
	if player's level is greater than 10:
		broadcast "%player% found diamonds!"
	else if player is sneaking:
		send "Psst, I won't tell anyone." to player
	else:
		send "You need level 11 for fame." to player

every 10 minutes:
	loop all players:
		give loop-player a cookie
		send "Time for a cookie!" to loop-player
```

- `if` runs lines only if something is true. `else if` and `else` are for the other cases.
- A condition alone on a line also works: if it isn't true, the rest of the lines there are skipped.
- `loop` repeats lines for each thing; `loop 5 times:` and `while <condition>:` repeat, too.
- `wait 5 seconds` goes on later, `stop` ends here.
- If `player` is clear, you can leave out `to player` in `send "Hi"`.

A script can't freeze the server. If one runs for too long without a `wait`, it is stopped and the log says at which line.

## Variables in short

A variable is a name in curly brackets that keeps a value.

| Written like this | Who knows it | How long |
|---|---|---|
| `{spawn}` | all scripts | for ever, also after a restart or a crash |
| `{-game}` | all scripts | until the server stops |
| `{_amount}` | only this event, command or function | until it ends |
| `{kills::*}` | a list: all of `{kills::1}`, `{kills::steve}` and so on | like the others |

```skript
variables:
	{coins::%player%} = 10

on death of player:
	add 1 to {deaths::%victim%}
	set {_lost} to {coins::%victim%} / 2
	remove {_lost} from {coins::%victim%}
	send "You died %{deaths::%victim%}% times and lost %{_lost}% coins." to victim

command /spawn:
	trigger:
		if {spawn} is not set:
			send "There is no spawn yet."
			stop
		teleport player to {spawn}

command /setspawn:
	permission: spawn.set
	trigger:
		set {spawn} to player's location
		send "Saved."
```

- Anything can be kept: numbers, texts, places, items, players, times.
- `variables:` gives values for variables that aren't set yet.
- A name can contain expressions, such as `%player%`. Every player gets an own variable that way. Players are saved by their
  unique id, so a new name changes nothing.
- Upper and lower case are the same: `{Spawn}` is `{spawn}`.
- `{name}` and the list `{name::*}` are different variables.
- With `loop {kills::*}:` you get each value as `loop-value` and its name in the list as `loop-index`.

## Commands

```skript
command /gift <player> <item> [<text="Have fun!">]:
	description: Sends a present
	usage: /gift <player> <item> [message]
	aliases: /present, /surprise
	permission: my.gift
	permission message: &cOnly friends can do this.
	executable by: players
	cooldown: 1 minute
	cooldown message: &cWait %remaining time%.
	cooldown bypass: my.gift.often
	trigger:
		give arg-2 to arg-1
		send "%player% sent you %arg-2%: %arg-3%" to arg-1
		send "Done."
```

Only `trigger:` is needed. Arguments stand in `< >` with their type, such as `player`, `number`, `text`, `item`, `timespan` or
`offline player`. Those in `[ ]` can be left out, and `=` gives the value for that case. In the trigger they are `arg-1`,
`arg-2` and so on, or `text-argument`. With a name, `<amount: number>`, the argument is also the variable `{_amount}`.

Who may use a command with a `permission:` is decided in `plugins/permissions.toml`, or with
`give permission "my.gift" to player` in a script. Operators may use everything.

## Functions

A function is a piece of script with a name that you can use in many places.

```skript
function reward(p: player, amount: number = 1):
	give {_p} {_amount} of diamond
	send "You got %{_amount}% diamonds" to {_p}

function double(n: number) :: number:
	return {_n} * 2

on first join:
	reward(player)
	reward(player, double(4))
```

## Options

Options are words that are replaced everywhere in the file before it is read. Use them for things people may want to change.

```skript
options:
	prefix: &8[&6Shop&8]&f
	price: 50

command /ticket:
	trigger:
		if {coins::%player%} < {@price}:
			send "{@prefix} You need {@price} coins."
			stop
		remove {@price} from {coins::%player%}
		give player paper named "&6Ticket"
```

## Finding mistakes

After `/skript reload` you see what couldn't be understood, for example:

```
hello.sk, line 4: I don't understand this line: brodcast "hi" (did you mean "broadcast "Hello everyone""?)
```

The other events and commands in the file still work. Common mistakes:

- a colon is missing at the end of `if`, `loop`, `else` or an event
- lines are moved to the right with tabs here and spaces there
- a quote is missing at the end of a text
- a `%` alone in a text: write `%%`

`/skript info hello` shows the mistakes again. While you try things out, `broadcast "%{_x}%"` shows what is in a variable.

## How to read the list

```
(give|add) %items% to %inventories/players% [now]
```

- `(a|b)` means: write one of them.
- `[a]` can be left out.
- `%items%` stands for a value of that type: write `5 diamonds`, `player's tool` or a variable there. With a plural you can write
  several: `a stick, 2 apples and a cookie`.
- `is` also means `are`, `is not`, `isn't` and so on.

## Events

All of them can begin with `on`, and end with `with priority ...`, which means nothing here.

### Players

**Someone joins for the first time**  
Knows `player`, `join message` (can be changed).

```
[player] first (join|login)[ing]
```

Example:

```skript
on first join:
	broadcast "Welcome %player%!"
```

**Someone joins**  
Knows `player`, `join message` (can be changed).

```
[player] (join|login|logging in)[ing]
```

Example:

```skript
on join:
	set join message to "&a+ %player%"
```

**Someone leaves**  
Knows `player`, `quit message` (can be changed).

```
[player] (quit[ting]|disconnect[ing]|log out|logging out|leav(e|ing))
```

Example:

```skript
on quit:
	set quit message to "&c- %player%"
```

**Someone writes in chat. In `chat format`, `{player}` and `{message}` stand for the name and the text; `%player%` and `%message%` work too**  
Knows `player`, `message` (can be changed), `chat format` (can be changed), `recipients` (can be changed). Can be cancelled.

```
[player] chat[ting]
```

Example:

```skript
on chat:
	set chat format to "&7%player%: &f%message%"
```

**Someone uses a command, also one that isn't from a script**  
Knows `player`, `command`, `full command`, `arguments`. Can be cancelled.

```
command [%texts%]
```

Example:

```skript
on command "/plugins":
	cancel event
```

**Someone presses the respawn button**  
Knows `player`, `respawn location` (can be changed).

```
[player] respawn[ing]
```

Example:

```skript
on respawn:
	set respawn location to {spawn}
```

**Someone or a mob steps on a pressure plate or tripwire**  
Knows `event-entity`, `player`, `event-block`. Can be cancelled.

```
(step[ping] on|tripping) [a] (pressure plate|button|trip[wire])
[a] (pressure plate|trip[wire]) (step|press|trip)[ping|ing]
```

Example:

```skript
on stepping on a pressure plate:
	send "Click" to player
```

**Someone comes onto a block of a kind**  
Knows `player`, `past location`, `new location`, `event-block`. Can be cancelled.

```
(walk[ing]|step[ping]) (on|over) %items%
```

Example:

```skript
on walking on gold block:
	push player upwards with speed 1
```

**Someone moves. This happens very often, so check the rarest thing first**  
Knows `player`, `past location`, `new location`, `event-block`. Can be cancelled.

```
[a] player ((turn[ing] around|rotat(e|ing))|((mov(e|ing)|walk[ing]|step[ping]) or (turn[ing] around|rotat(e|ing)))|mov(e|ing)|walk[ing]|step[ping])
any move
```

Example:

```skript
on player move:
	if block below player is ice:
		send action bar "Careful!" to player
```

**Someone is moved somewhere else, by a command, a portal, an ender pearl or a script**  
Knows `player`, `past location`, `new location` (can be changed). Can be cancelled.

```
[player] teleport[ing]
```

Example:

```skript
on teleport:
	play sound "entity.enderman.teleport" to player
```

**Someone jumps**  
Knows `player`.

```
[player] jump[ing]
```

Example:

```skript
on jump:
	chance of 1%:
		send "Boing"
```

**Someone starts or stops sneaking**  
Knows `player`, `sneaking`.

```
[player] toggl(e|ing) sneak
[player] sneak toggl(e|ing)
[player] sneak[ing]
```

Example:

```skript
on sneak toggle:
	if player is sneaking:
		send "Shh"
```

**Someone starts or stops running**  
Knows `player`, `sprinting`.

```
[player] toggl(e|ing) sprint
[player] sprint toggl(e|ing)
[player] sprint[ing]
```

Example:

```skript
on sprint toggle:
	send "Run"
```

**Someone starts or stops flying**  
Knows `player`, `flying`. Can be cancelled.

```
[player] toggl(e|ing) flight
[player] (flight|fly) toggl(e|ing)
```

Example:

```skript
on flight toggle:
	cancel event
	push player forwards with speed 2
```

**Someone selects another hotbar slot**  
Knows `player`, `new slot`, `event-item`.

```
[player['s]] (tool|item held|held item) change
[player['s]] hotbar slot change
```

Example:

```skript
on tool change:
	send action bar "%player's tool%" to player
```

**The game mode of someone changes**  
Knows `player`, `gamemode`, `past gamemode`. Can be cancelled.

```
[player] game mode change [to %gamemodes%]
```

Example:

```skript
on gamemode change to creative:
	broadcast "%player% can build now"
```

**The experience level of someone changed**  
Knows `player`, `new level`, `old level`.

```
[player] level (change|up|down)
```

Example:

```skript
on level up:
	send "&aLevel %new level%!"
```

**Someone eats or gets hungry**  
Knows `player`, `new food level` (can be changed), `old food level`. Can be cancelled.

```
[player] (food|hunger) (level|met(er|re)|bar) chang(e|ing)
```

Example:

```skript
on food level change:
	cancel event
```

**Someone gets experience points**  
Knows `player`, `experience` (can be changed). Can be cancelled.

```
[player] (level progress|[e]xp|experience) (change|update|increase|gain)
[player] (gain|receive)[ing] (experience|xp)
```

Example:

```skript
on xp change:
	set event-experience to event-experience * 2
```

**Someone goes to bed**  
Knows `player`, `event-block`. Can be cancelled.

```
bed enter[ing]
[player] enter[ing] [a] bed
```

Example:

```skript
on bed enter:
	cancel event
	send "No time to sleep" to player
```

**Someone gets up**  
Knows `player`.

```
bed leav(e|ing)
[player] leav(e|ing) [a] bed
```

Example:

```skript
on bed leave:
	send "Good morning" to player
```

**Someone types a command of a script and needs suggestions. Better use `suggestions:` in the command**  
Knows `player`, `command`, `full input`, `current input`, `tab completions` (can be changed). Can be cancelled.

```
tab complet(e|ion|ing) [(of|for) %texts%]
```

Example:

```skript
on tab complete of "/pay":
	remove "%player%" from tab completions
```

**Someone made an advancement**  
Knows `player`, `advancement`.

```
[player] advancement [complete|earn|made] [%texts%]
```

Example:

```skript
on advancement "story/mine_diamond":
	give player 5 gold ingots
```

**Someone came into another world**  
Knows `player`, `past world`, `new world`.

```
[player] world chang(e|ing)
[player] chang(e|ing) world[s]
```

Example:

```skript
on world change:
	send "You are in %player's world% now"
```

**Someone walks into a box with two corners, or near a place, or out of it. If the event is cancelled they stay where they were. Teleporting doesn't count**  
Knows `player`, `past location`, `new location`. Can be cancelled.

```
[player] (enter[ing]|(leav(e|ing)|exit[ing])) [the] (area|region) (between|from) %location% (and|to) %location%
[player] (enter[ing]|(leav(e|ing)|exit[ing])) [the] (area|region) within %number% (block|meter|metre)[s] (of|around) %location%
```

Example:

```skript
on entering the area between {arena::1} and {arena::2}:
	send title "&cArena" to player
```

**Someone walks into another chunk, 16 by 16 blocks**  
Knows `player`, `past location`, `new location`. Can be cancelled.

```
[player] (enter[ing] [a] [new]|chang(e|ing)) chunk[s]
```

Example:

```skript
on entering a new chunk:
	send action bar "%chunk id of player%" to player
```

### Clicks, blocks and items

**Someone clicks on a block, a mob or into the air. A left click on a mob is an attack, see `on damage`**  
Knows `player`, `event-block`, `event-entity`, `event-item`, `click type`. Can be cancelled.

```
[(right|left)[ ]][mouse[ ]]click[ing] [on %entitytypes/items%] [(with|using|holding) %items%]
[(right|left)[ ]][mouse[ ]]click[ing] (with|using|holding) %items% on %entitytypes/items%
```

Example:

```skript
on right click with stick:
	if player's tool is named "&dMagic wand":
		strike lightning at player's target block
```

**Someone breaks a block. `drops` and `experience` are what comes out of it; both can be changed**  
Knows `player`, `event-block`, `drops` (can be changed), `dropped experience` (can be changed). Can be cancelled.

```
[block] (break[ing]|min(e|ing)) [[of] %items%]
```

Example:

```skript
on break of diamond ore:
	broadcast "%player% found diamonds!"
```

**Someone places a block**  
Knows `player`, `event-block`. Can be cancelled.

```
[block] (plac(e|ing)|build[ing]) [[of] %items%]
```

Example:

```skript
on place of tnt:
	cancel event
	send "&cNo TNT here"
```

**Someone begins to break a block**  
Knows `player`, `event-block`, `event-item`. Can be cancelled.

```
[block] damag(e|ing) [of] %items%
block (damag(e|ing)|hit[ting])
(start|begin) (break|min)ing
```

Example:

```skript
on block damage:
	if block is bedrock:
		send "No way"
```

**Someone throws an item away**  
Knows `player`, `event-item`. Can be cancelled.

```
[player] drop[ping] [[of] %items%]
```

Example:

```skript
on drop of diamond:
	cancel event
```

**Someone picks up an item**  
Knows `player`, `event-item`. Can be cancelled.

```
[player] (pick up|picking up) [[of] %items%]
```

Example:

```skript
on pickup of diamond:
	send "Shiny"
```

**Someone clicks a slot. The items of menus from scripts stay where they are anyway**  
Knows `player`, `inventory`, `slot`, `clicked slot number`, `event-item`, `click type`. Can be cancelled.

```
[player] inventory[ ]click[ing] [[(at|on)] %items%]
[player] menu click[ing]
```

Example:

```skript
on inventory click:
	if name of event-inventory is "&8Shop":
		if clicked slot number is 13:
			send "Bought"
```

**Someone closes a chest or a menu of a script. `event-entity` is the minecart, boat or animal it belongs to**  
Knows `player`, `inventory`, `event-block`, `event-entity`.

```
[player] inventory clos(e|ing)
[player] clos(e|ing) [of] [an] inventory
```

Example:

```skript
on inventory close:
	send "Bye"
```

**Someone opens a chest, a furnace and so on, or a menu of a script. `event-block` is the chest, `event-entity` the minecart, boat or animal with a chest**  
Knows `player`, `inventory`, `event-block`, `event-entity`. Can be cancelled.

```
[player] inventory open[ed|ing]
[player] open[ing] [of] [an] inventory
```

Example:

```skript
on inventory open:
	if event-block is an ender chest:
		cancel event
```

**Someone finishes eating or drinking**  
Knows `player`, `event-item`. Can be cancelled.

```
[player] ((eat|drink)[ing]|consum(e|ing)) [[of] %items%]
```

Example:

```skript
on consume of golden apple:
	broadcast "%player% feels strong"
```

**Any left click, also into the air**  
Knows `player`, `event-item`.

```
[player] (arm swing[ing]|swing[ing] arm|swing[ing])
```

Example:

```skript
on arm swing:
	send action bar "Swoosh" to player
```

**Someone presses the key that swaps the items of both hands. Good as a key for menus. `item` is what they hold now**  
Knows `player`, `event-item`, `off hand item`. Can be cancelled.

```
swap[ping of] [(hand|held)] item[s]
[player] swap[ping] [of] hand[s] [item[s]]
```

Example:

```skript
on swap hand items:
	cancel event
	send "No" to player
```

**Someone wrote on a sign. The lines can be changed**  
Knows `player`, `event-block`, `front`, `line 1` (can be changed), `line 2` (can be changed), `line 3` (can be changed), `line 4` (can be changed). Can be cancelled.

```
sign (chang[e]|edit)[ing]
[player] (chang[e]|edit)[ing] [a] sign
```

Example:

```skript
on sign change:
	if line 1 is "[shop]":
		set line 1 to "&2[Shop]"
		set line 4 to "&8%player%"
```

**Someone took something out of a crafting table or their own crafting slots**  
Knows `player`, `event-item`.

```
[player] craft[ing] [[of] %items%]
```

Example:

```skript
on craft of diamond sword:
	broadcast "%player% is armed"
```

**Someone enchanted an item at an enchanting table**  
Knows `player`, `event-item`, `enchantment cost`.

```
[item] enchant[ing]
```

Example:

```skript
on enchant:
	send "Magic!" to player
```

**The tool of someone broke**  
Knows `player`, `event-item`.

```
[player] tool break[ing]
[player] break[ing] (a|the|) tool
```

Example:

```skript
on tool break:
	send "Make a new one" to player
```

**Someone takes up water, lava and so on, or pours it out**  
Knows `player`, `event-block`, `event-item`, `fill`. Can be cancelled.

```
bucket fill[ing]
[player] fill[ing] [a] bucket
bucket empty[ing]
[player] empty[ing] [a] bucket
```

Example:

```skript
on bucket empty:
	if event-item is lava bucket:
		cancel event
```

**An item comes to lie on the ground**  
Knows `event-entity`, `event-item`. Can be cancelled.

```
(item spawn[ing]|spawn[ing] of item) [[of] %items%]
```

Example:

```skript
on item spawn of rotten flesh:
	cancel event
```

**Someone catches something with a fishing rod**  
Knows `player`, `event-item`. Can be cancelled.

```
[player] (fish[ing]|fish[ing] catch|fish caught) [[of] %items%]
```

Example:

```skript
on fishing:
	send "A %event-item%!" to player
```

**Fire destroys a block**  
Knows `event-block`. Can be cancelled.

```
[block] (burn[ing]) [[of] %items%]
```

Example:

```skript
on burn of oak log:
	cancel event
```

**Fire begins somewhere; `block` is where the fire will be**  
Knows `event-block`, `player`. Can be cancelled.

```
[block] ignit(e|ion|ing)
```

Example:

```skript
on ignition:
	cancel event
```

**A plant or tree grows. The block is still as it was before**  
Knows `event-block`. Can be cancelled.

```
(grow[th]|growing) [of %items%]
```

Example:

```skript
on grow of wheat:
	chance of 50%:
		cancel event
```

**Leaves without a tree fall off**  
Knows `event-block`. Can be cancelled.

```
leaves decay[ing]
```

Example:

```skript
on leaves decay:
	cancel event
```

### Mobs and fights

**Someone or a mob gets health back, in hearts**  
Knows `event-entity`, `heal amount` (can be changed). Can be cancelled.

```
heal[ing] [of %entitytypes%] [by <.+>]
```

Example:

```skript
on healing of player:
	set heal amount to 1
```

**An arrow, snowball, potion and so on flies off**  
Knows `projectile`, `shooter`. Can be cancelled.

```
[projectile] (shoot|launch)[ing] [[of] %entitytypes%]
```

Example:

```skript
on shoot:
	if projectile is an arrow:
		ignite projectile
```

**A mob decides to attack someone**  
Knows `event-entity`, `target`. Can be cancelled.

```
[entity] target[ing] [[by] %entitytypes%]
```

Example:

```skript
on target:
	if target is op:
		cancel event
```

**Someone tames an animal**  
Knows `player`, `event-entity`. Can be cancelled.

```
[entity] tam(e|ing) [of %entitytypes%]
```

Example:

```skript
on tame:
	send "A friend!" to player
```

**Someone gets on a horse, boat, minecart and so on**  
Knows `event-entity`, `player`, `vehicle`. Can be cancelled.

```
vehicle enter
enter[ing] [a] vehicle
mount[ing]
```

Example:

```skript
on vehicle enter:
	send "Hold tight" to event-entity
```

**Someone gets off again. The key can be stopped with `cancel event`**  
Knows `event-entity`, `player`, `vehicle`. Can be cancelled.

```
vehicle exit
exit[ing] [a] vehicle
dismount[ing]
```

Example:

```skript
on dismount:
	if vehicle is a boat:
		cancel event
```

**Someone moves with a horse, boat and so on. This happens very often**  
Knows `player`, `vehicle`, `past location`, `new location`. Can be cancelled.

```
vehicle move
[player] rid(e|ing)
```

Example:

```skript
on vehicle move:
	if block below vehicle is ice:
		make player dismount
```

**Lightning strikes**  
Knows `event-location`. Can be cancelled.

```
lightning [strike]
```

Example:

```skript
on lightning strike:
	cancel event
```

**Someone loses health. The damage is in hearts**  
Knows `victim`, `attacker`, `damage` (can be changed), `damage cause`, `projectile`. Can be cancelled.

```
damag(e|ing) [of %entitytypes%] [by %entitytypes/items%]
```

Example:

```skript
on damage of player:
	if damage cause is fall:
		cancel event
```

**Someone or a mob died**  
Knows `victim`, `attacker`, `death message` (can be changed), `damage cause`, `drops` (can be changed).

```
death [of %entitytypes%]
```

Example:

```skript
on death of player:
	if attacker is a player:
		add 1 to {kills::%attacker%}
```

**A player killed a mob or another player**  
Knows `player`, `victim`, `death message` (can be changed), `damage cause`, `drops` (can be changed).

```
[player] kill[ing] [[of] %entitytypes%]
```

Example:

```skript
on kill of zombie:
	add 5 to player's balance
```

**A mob appears**  
Knows `event-entity`. Can be cancelled.

```
[mob] spawn[ing] [of %entitytypes%]
```

Example:

```skript
on spawn of phantom:
	cancel event
```

**An arrow, snowball and so on hits something**  
Knows `projectile`, `shooter`, `victim`, `hit location`, `hit block`.

```
projectile hit
[(on|of)] %entitytypes% (hit|land)[ing]
```

Example:

```skript
on projectile hit:
	if projectile is a snowball:
		create explosion of force 2 at projectile
```

**Something is about to explode**  
Knows `event-entity`, `explosion location`, `explosion power` (can be changed). Can be cancelled.

```
explo(d(e|ing)|sion) [of [a[n]] %entitytypes%]
entity explo(d(e|ing)|sion)
```

Example:

```skript
on explode:
	cancel event
```

### Server and time

**This script was just loaded, also after a reload**

```
[script] (load|init|enabl)(e|ing|)
```

Example:

```skript
on load:
	set {-game} to false
```

**This script is about to be reloaded or turned off, or the server stops**

```
[script] (unload|stop|disabl)(e|ing|ping|)
```

Example:

```skript
on unload:
	broadcast "Back soon"
```

**The server has started**

```
(server|skript) (start|load|enabl)(e|ing|)
```

Example:

```skript
on server start:
	set {started} to now
```

**The server stops**

```
(server|skript) (stop|unload|disabl)(e|ing|ping|)
```

Example:

```skript
on server stop:
	log "Good night"
```

**Again and again**  
Knows `event-world`.

```
every [real] %timespan% [in [world[s]] %worlds%]
```

Example:

```skript
every 5 minutes:
	broadcast "&eDon't forget to vote!"
```

**At a time of day in the game, or in real life with `real time`**  
Knows `event-world`.

```
at %time% (in real time|real time|(of|on) [the] server clock)
at %time% [in [world[s]] %worlds%]
```

Example:

```skript
at 18:00:
	broadcast "The sun goes down"
```

**The weather changes**  
Knows `new weather`, `event-world`. Can be cancelled.

```
weather change [to %weathertypes%]
```

Example:

```skript
on weather change to rain:
	broadcast "It rains"
```

## Variables

**A global variable. It keeps its value for ever, also when the server restarts. Names can have spaces, and upper and lower case are the same**

```
{name}
```

Example:

```skript
set {spawn} to player's location
```

**A local variable: only this event, command or function knows it, and it is gone at the end**

```
{_name}
```

Example:

```skript
set {_amount} to 5
```

**Global, but only in memory: it is gone when the server stops**

```
{-name}
```

Example:

```skript
set {-game running} to true
```

**Names can contain expressions. A player in a name is saved with the unique id, so it still works after a name change**

```
{name::%player%}
```

Example:

```skript
set {money::%player%} to 100
```

**A list. Every value has an index: `{list::1}`, `{list::bob}`. Lists can be in lists: `{homes::%player%::*}`**

```
{list::*}
```

Example:

```skript
add player to {members::*}
```

### Variables: things to do

**Adds to a number, puts something at the end of a list, or gives items**

```
(add|give) %objects% to %objects%
```

Example:

```skript
add 5 to {points::%player%}
```

**Adds to a number**

```
increase %objects% by %objects%
```

Example:

```skript
increase {points} by 5
```

**Gives items or experience points**

```
(give|award) %players% %objects%
```

Example:

```skript
give player 5 diamonds
```

**Removes everything that is the same from a list or inventory**

```
remove (all|every) %objects% from %objects%
```

Example:

```skript
remove all dirt from player's inventory
```

**Takes away from a number, a list or an inventory**

```
(remove|subtract) %objects% from %objects%
```

Example:

```skript
remove 10 from {money::%player%}
```

**Takes away from a number**

```
(reduce|decrease) %objects% by %objects%
```

Example:

```skript
reduce {points} by 1
```

**Sets something back to normal**

```
reset %objects%
```

Example:

```skript
reset player's walk speed
```

**Changes a variable or something else that can be changed**

```
set %objects% to %objects%
```

Example:

```skript
set {money::%player%} to 100
```

**Deletes a variable, a list, a mob or a block, or empties an inventory**

```
(delete|clear) %objects%
```

Example:

```skript
delete {homes::%player%::*}
```

## Lists

**Only the values that fit. `input` is the value that is looked at**

```
%objects% where [<condition>]
```

Example:

```skript
send "Hi" to (all players where [input is sneaking])
```

**Every value becomes something else. `input` is the value, `input index` its place in the list**

```
%objects% (transformed using|transformed with) [<value>]
```

Example:

```skript
set {_double::*} to {_x::*} transformed using [input * 2]
```

**Makes one value out of a list. `reduced value` is what came out so far, `input` the next value**

```
%objects% (reduced with|reduced to|reduced by) [<value>]
```

Example:

```skript
set {_sum} to {_x::*} reduced with [reduced value + input]
```

**Changes every value of a list variable; the indices stay**

```
transform %objects% (using|with) <value>
```

Example:

```skript
transform {prices::*} using input * 1.1
```

**Keeps only the values in a list variable that fit the conditions below**

```
filter %objects% to match [(any|all)]
```

Example:

```skript
filter {_x::*} to match all:
	input is a number
	input > 5
```

**Sorts a list variable by something else than the values themselves**

```
sort %objects% [in (ascending|descending) order] (by|based on) <value>
```

Example:

```skript
sort {_players::*} in descending order by {kills::%input%}
```

**The second is used if the first isn't set**

```
%objects% ? %objects%
%objects% otherwise %objects%
```

Example:

```skript
send "%{nick::%player%} ? player%"
```

**One of two values**

```
%objects% if <condition> else %objects%
```

Example:

```skript
send "on" if {pvp} is true else "off"
```

**A condition as true or false**

```
whether <condition>
```

Example:

```skript
set {_sneaks} to whether player is sneaking
```

### Lists: things to do

**Copies a list with its indices**

```
copy %objects% [in]to %objects%
```

Example:

```skript
copy {_old::*} to {_new::*}
```

**Sorts the values of a list variable and numbers them again**

```
sort %objects% [in (descending|ascending) order]
```

Example:

```skript
sort {scores::*} in descending order
```

**Mixes a list variable**

```
shuffle %objects%
```

Example:

```skript
shuffle {queue::*}
```

**Puts something between the values of a list variable, which gets new numbers. 1 is the first place**

```
insert %objects% at [the] (start|end) of %objects%
insert %objects% at [the] position %number% (of|in) %objects%
```

Example:

```skript
insert "stone" at position 2 of {list::*}
```

**Each one gets what the other one had: variables, lists, blocks or slots of a menu**

```
swap [the] [values of] %objects% (with|and) %objects%
```

Example:

```skript
swap {_a} with {_b}
```

### Lists: values

**How many values there are**

```
[the] (amount|number|size) of %objects%
%objects%'[s] (amount|size)
```

Example:

```skript
send "%size of {members::*}% members"
```

**The indices, sorted by their values: good for top lists**

```
[(the|all [[of] the])] (indexes|indices) of %objects% in (ascending|descending) order
sorted (indexes|indices) of %objects% in (ascending|descending) order
```

Example:

```skript
set {_top::*} to indices of {money::*} in descending order
```

**Which entry of a list variable has the highest or lowest value: who has won**

```
[the] index of [the] (highest|biggest|(lowest|smallest)) value (of|in) %objects%
```

Example:

```skript
broadcast "%index of the highest value of {points::*}% has won!"
```

**Which entries of a list variable have the highest or lowest values, the best one first. All that a leaderboard needs**

```
[the] indices of [the] (highest|biggest|(lowest|smallest)) %number% values (of|in) %objects%
```

Example:

```skript
loop indices of the highest 10 values of {kills::*}:
	send "%loop-value%: %{kills::%loop-value%}%"
```

**The indices of a list**

```
[(the|all [[of] the])] (indexes|indices) of %objects%
%objects%'[s] (indexes|indices)
```

Example:

```skript
loop indices of {homes::%player%::*}:
	send loop-value
```

**The first or last value**

```
[the] (first|last) element [out] of %objects%
[the] (first|last) (value|item|thing|entry) (of|in) %objects%
```

Example:

```skript
send first element of {list::*}
```

**Some values from the start or end**

```
[the] (first|last) %number% elements [out] (of|in) %objects%
```

Example:

```skript
loop first 10 elements of {_top::*}:
	send loop-value
```

**One of the values by chance**

```
[a] random element [out] (of|in) %objects%
[a] random value [out] (of|in) %objects%
```

Example:

```skript
give player random element of diamond, emerald and gold ingot
```

**One of the values of this type by chance**

```
[a] random ((number|integer)|(text|string)|colo[u]r|(location|place)|(item|item type)|block|player|(entity|mob)|world|time span) [out] of %objects%
```

Example:

```skript
set {_color} to random color of red, green and blue
```

**Some different values by chance**

```
%number% random elements [out] (of|in) %objects%
```

Example:

```skript
set {_winners::*} to 3 random elements of all players
```

**One value by its place**

```
[the] %number%(st|nd|rd|th) [[to] last] element [out] (of|in) %objects%
element %number% (of|in) %objects%
```

Example:

```skript
send 3rd element of {_top::*}
```

**A part of a list**

```
[the] elements (from|between) %number% (to|and) %number% [out] (of|in) %objects%
```

Example:

```skript
loop elements from 11 to 20 of {_top::*}:
	send loop-value
```

**The values from small to big, or by the alphabet**

```
sorted %objects%
```

Example:

```skript
loop sorted {names::*}:
	send loop-value
```

**The values from the last to the first**

```
reversed %objects%
```

Example:

```skript
loop reversed {log::*}:
	send loop-value
```

**The values in random order**

```
shuffled %objects%
```

Example:

```skript
set {_order::*} to shuffled all players
```

**Every value only once**

```
(unique|distinct) %objects%
```

Example:

```skript
set {_x::*} to unique {_x::*}
```

**All values without some**

```
%objects% (except|excluding|not including) %objects%
```

Example:

```skript
send "Hi" to all players except player
```

**Where a value is in a list**

```
[the] [(first|last|all)] ind(ex|ices) of [the] value %objects% in %objects%
```

Example:

```skript
send "%all indices of the value 5 in {list::*}%"
```

**How many values a list has, together with those in the lists inside it**

```
[the] recursive (size|amount|number) of %objects%
```

Example:

```skript
send "%recursive size of {homes::*}%"
```

**Sorted by the alphabet**

```
alphabetically sorted %objects%
```

Example:

```skript
loop alphabetically sorted {names::*}:
	send loop-value
```

**Yes becomes no**

```
[the] (inverse|opposite)[s] of %booleans%
```

Example:

```skript
set {pvp} to the inverse of {pvp}
```

**For conditions: one of them is enough**

```
(any [one]|one) of [the] %objects%
```

Example:

```skript
if any of {_x::*} is 5:
	send "yes"
```

**A part of a long list, 10 values if nothing else is said. For lists in chat and menus with several pages**

```
page %number% of %objects% [with %number% [(entries|values|lines)] (per|on each|on a) page]
```

Example:

```skript
send page 2 of {warps::*} with 8 per page
```

**How many pages a list needs; an empty list has one**

```
[the] page count of %objects% [with %number% [(entries|values|lines)] (per|on each|on a) page]
```

Example:

```skript
send "Page 1 of %page count of {warps::*} with 8 per page%"
```

**The highest or lowest values of a list, sorted**

```
[the] (highest|biggest|(lowest|smallest)) %number% values (of|in) %objects%
```

Example:

```skript
send "Best times: %the lowest 3 values of {times::*}%"
```

**Only some values of a list, always with the same distance**

```
every %number%(st|nd|rd|th) (value|element) (of|in) %objects%
```

Example:

```skript
loop every 2nd value of {players::*}:
	add loop-value to {red team::*}
```

**What is in both lists**

```
[the] common (values|elements) of %objects% and %objects%
```

Example:

```skript
set {_both::*} to common values of {friends::a::*} and {friends::b::*}
```

**What a list has most often. The first one counts if several do**

```
[the] most common (value|element) (of|in) %objects%
```

Example:

```skript
send "%most common value of {votes::*}% wins"
```

**How often a list has a value**

```
[the] number of times %object% (is|appears|occurs) in %objects%
```

Example:

```skript
send "%number of times "red" is in {votes::*}% votes for red"
```

**The list goes round: with 1 the last value becomes the first, with -1 the first one becomes the last**

```
%objects% shifted by %number%
```

Example:

```skript
set {turns::*} to {turns::*} shifted by -1
```

**One value by chance, where some come more often: each one has a number, and twice the number means twice as often. Good for crates and lucky blocks**

```
[a] random (value|element) [out] of %objects% weighted by %numbers%
```

Example:

```skript
give player random value of diamond, iron ingot and dirt weighted by 1, 10 and 50
```

## Numbers and chance

**Calculating, also with times, dates and vectors. `+` joins texts**

```
%number% + %number%
%number% - %number%
%number% * %number%
%number% / %number%
%number% ^ %number%
(...)
```

Example:

```skript
set {_x} to (5 + 3) * 2
```

### Numbers and chance: conditions

**True by luck, in so many of 100 cases. Without % the number is from 0 to 1**

```
chance of %number%(%| percent|) [(fails|failed)]
```

Example:

```skript
chance of 20%:
	give player diamond
```

**Can it be divided without a rest?**

```
%numbers% is [evenly] divisible by %number% [with [a] tolerance [of] %number%]
%numbers% can be [evenly] divided by %number% [with [a] tolerance [of] %number%]
```

Example:

```skript
if {_n} is divisible by 5:
	send "yes"
```

**Can it be divided by 2?**

```
%numbers% is [an] (even|odd) [number[s]]
```

Example:

```skript
if player's level is even:
	give player an emerald
```

**Has it nothing after the point? Good for amounts that players type**

```
%numbers% is [a] whole [number[s]]
```

Example:

```skript
if {_amount} is not a whole number:
	send "&cOnly whole numbers, please"
```

**True by chance: 1 in 100 is the same as `chance of 1%`**

```
[a] %number% (in|out of) %number% chance
```

Example:

```skript
on break of stone:
	a 1 in 50 chance:
		drop diamond at block
```

### Numbers and chance: values

**A number by chance, both ends included**

```
[a] random (integer|number) [(from|between)] %number% (to|and) %number%
```

Example:

```skript
set {_dice} to random integer between 1 and 6
```

**Several numbers by chance**

```
%number% random (integer|number)s (from|between) %number% (to|and) %number%
```

Example:

```skript
set {_lotto::*} to 6 random integers between 1 and 49
```

**An angle. Everything here counts in degrees**

```
%number% degree[s]
%number% radian[s]
```

Example:

```skript
set yaw of player to 90 degrees
```

**All letters from one to another**

```
[(all [[of] the]|the)] [alphanumeric] characters (between|from) %text% (and|to) %text%
```

Example:

```skript
loop characters from "a" to "f":
	send loop-value
```

**All whole numbers from one to another**

```
[(all [[of] the]|the)] (numbers|integers|decimals) (between|from) %number% (and|to) %number%
```

Example:

```skript
loop integers from 1 to 10:
	send "%loop-value%"
```

**How far two numbers, times or dates are apart**

```
[the] difference (between|of) %object% and %object%
```

Example:

```skript
set {_d} to difference between {a} and 5
```

**A part of a number**

```
%number%(%| percent) of %numbers%
```

Example:

```skript
set {_tax} to 10% of {_price}
```

**What is left after dividing**

```
%numbers% (mod|modulo) %number%
```

Example:

```skript
if {_n} mod 2 is 0:
	send "even"
```

**Makes whole numbers**

```
[a|the] (round[ed] down|round[ed] up|round[ed]) %numbers%
%numbers% (round[ed] down|round[ed] up|round[ed])
```

Example:

```skript
send "%rounded down 5.7%"
```

**Numbers with the same distance between them, also downwards**

```
(numbers|integers) from %number% to %number% in steps of %number%
```

Example:

```skript
loop numbers from 100 to 0 in steps of 25:
	send "%loop-value%"
```

**Roman numerals, from 1 to 3999**

```
%numbers% (as|in) roman [(numeral|number)[s]]
```

Example:

```skript
send "Sharpness %4 as roman numeral%"
```

**1st, 2nd, 3rd and so on**

```
%numbers% as [an] ordinal [number]
```

Example:

```skript
broadcast "%player% finished %{_place} as ordinal%!"
```

**Big numbers as 1.5k or 2M, times as 1h 5m 3s**

```
%numbers/timespans% in short [form]
```

Example:

```skript
set line 1 of player's sidebar to "&6%player's balance in short form%"
```

**Zeros in front, so that all numbers have the same length**

```
%numbers% with [at least] %number% digits
```

Example:

```skript
send "Ticket %{_n} with 4 digits%"
```

## Clickable text

**Opens a page, runs a command, writes something into the chat bar, copies, or shows text under the mouse. It lasts until the next such tag or `</link>`, `</cmd>` and so on**

```
<link:https://example.com>text
<cmd:/spawn>text
<sgt:/msg >text
<copy:text>text
<tooltip:text>text
```

Example:

```skript
send "<cmd:/spawn><tooltip:&7Click me>&a[Go to spawn]"
```

## Items

**Items and blocks are written as people say them. A word that several items end with, such as `sword` or `log`, means all of them. Details of blocks go into brackets**

```
5 diamonds
a diamond sword of sharpness 5
any sword
oak stairs[facing=east]
```

Example:

```skript
give player diamond sword of sharpness 5 and unbreaking 3
```

### Items: things to do

**Adds enchantments to an item in a slot or variable**

```
enchant %items% with %enchantments%
```

Example:

```skript
enchant player's tool with sharpness 5
```

**Removes all enchantments**

```
disenchant %items%
```

Example:

```skript
disenchant player's tool
```

**Makes an item new again**

```
(repair|mend) %items%
```

Example:

```skript
repair player's tool
```

**The item never breaks**

```
make %items% unbreakable
```

Example:

```skript
make player's tool unbreakable
```

**Uses up a tool, or makes it new again**

```
damage %items% by %number%
(repair|mend) %items% [by %number%]
```

Example:

```skript
damage player's tool by 5
repair player's tool
```

### Items: conditions

**Does it have enchantments?**

```
%items% is enchanted [with %enchantments%]
```

Example:

```skript
if player's tool is enchanted with sharpness:
	send "Ouch"
```

**Does it have this name? Colours don't count**

```
%items% is (named|called) %texts%
```

Example:

```skript
if player's tool is named "&dMagic wand":
	send "Abracadabra"
```

**Can it be placed?**

```
%items% is [a] block[s]
```

Example:

```skript
if player's tool is a block:
	send "Build!"
```

**Do several fit in one slot?**

```
%items% is stackable
```

Example:

```skript
if player's tool is stackable:
	send "Yes"
```

**Has the item this hidden mark?**

```
%items% is marked (as|with) %texts%
```

Example:

```skript
on right click:
	if player's tool is marked as "fire wand":
		make player shoot a small fireball
```

**Can players eat it?**

```
%items% is (edible|food)
```

Example:

```skript
if player's tool is edible:
	send "Yummy"
```

### Items: values

**An item with an own name**

```
%items% (named|with name[s]|with [the] display name) %text%
```

Example:

```skript
give player stick named "&dMagic wand"
```

**An item with text below its name. Several texts are several lines, `||` starts a new line too**

```
%items% with [(a|the)] lore %texts%
```

Example:

```skript
give player stick named "&dWand" with lore "&7Right click" and "&7to use"
```

**An item with enchantments**

```
%items% of %enchantments%
%items% enchanted with %enchantments%
```

Example:

```skript
give player bow enchanted with {_ench} and infinity 1
```

**A number of an item**

```
%number% [of] %item%
```

Example:

```skript
give player {_n} of diamond
```

**An item that never breaks**

```
[an] unbreakable %items%
```

Example:

```skript
give player unbreakable diamond pickaxe
```

**An item that shimmers as if enchanted**

```
(glowing|shiny) %items%
%items% with [enchant[ment]] glint
```

Example:

```skript
give player glowing stick
```

**An item that was used already**

```
%items% with (damage|data) [value] %number%
%items% damaged by %number%
```

Example:

```skript
give player iron pickaxe damaged by 100
```

**The head of a player**

```
(skull|head) of %players/texts%
%players%'[s] (skull|head)
player (skull|head) of %players/texts%
```

Example:

```skript
give player skull of player
```

**Only the kind of the item**

```
[a] [plain|unmodified] %items% without (name|lore|enchantments|anything)
```

Example:

```skript
give player player's tool without anything
```

**The name of an item, a player, a menu or a mob. Empty for items without an own name** (can be changed)

```
[the] name[s] of %items/inventories/players/entities/worlds%
%items/inventories/players/entities/worlds%'[s] name[s]
[the] (display|custom) name[s] of %items/inventories%
%items/inventories%'[s] (display|custom) name[s]
```

Example:

```skript
if name of player's tool is "&dMagic wand":
	send "Whoosh"
```

**The text below the name of an item, line by line** (can be changed)

```
[the] lore of %items%
%items%'[s] lore
```

Example:

```skript
set lore of player's tool to "&7Old" and "&7and rusty"
```

**One line of the lore, the first is 1** (can be changed)

```
[the] line %number% of [the] lore of %item%
[the] line %number% of %item%'[s] lore
[the] %number%(st|nd|rd|th) line of [the] lore of %item%
```

Example:

```skript
send line 1 of lore of player's tool
```

**How many are in the stack** (can be changed)

```
[the] (item|stack) (amount|size|number) of %items%
%items%'[s] [item] (amount|stack size)
```

Example:

```skript
set item amount of player's tool to 5
```

**Only the kind of an item or block, without name and number**

```
[the] (type|material|id) of %items%
%items%'[s] (type|material|id)
```

Example:

```skript
if type of player's tool is diamond:
	send "Diamonds"
```

**All enchantments of an item**

```
[the] enchantments of %items%
%items%'[s] enchantments
```

Example:

```skript
loop enchantments of player's tool:
	send "%loop-value%"
```

**How strong an enchantment is; 0 if it isn't there**

```
[the] [enchant[ment]] level of %enchantment% (on|of) %items%
[the] %enchantment% [enchant[ment]] level (on|of) %items%
%items%'[s] %enchantment% [enchant[ment]] level
```

Example:

```skript
send sharpness level of player's tool
```

**How much of the durability is used up** (can be changed)

```
[the] (damage|used durability) [value] of %items%
%items%'[s] (damage|used durability) [value]
```

Example:

```skript
send damage of player's tool
```

**Every single kind of a group**

```
[(all [[of] the]|the|every)] item[s] of type[s] %items%
```

Example:

```skript
loop items of type wool:
	give player loop-value
```

**How much use an item lasts, 0 if it never breaks**

```
[the] max[imum] (durability|damage) of %items%
%items%'[s] max[imum] (durability|damage)
```

Example:

```skript
send "%max durability of player's tool%"
```

**How much use is left in an item** (can be changed)

```
[the] [remaining] durability of %items%
%items%'[s] [remaining] durability
```

Example:

```skript
if durability of player's tool < 10:
	send "Careful!"
```

**How many of an item fit in a slot**

```
[the] max[imum] stack[( |-)size] of %items%
%items%'[s] max[imum] stack[( |-)size]
```

Example:

```skript
send "%max stack size of egg%"
```

**A potion, splash potion, lingering potion or tipped arrow with an effect of your choice, for 3 minutes if you don't say how long. Write it several times for several effects. It gets a name if it has none**

```
%items% with [potion] effect %potion effect type% [[of] (level|tier)] [%number%] [(for|lasting) %timespan%]
```

Example:

```skript
give player splash potion with effect speed 2 for 30 seconds
```

**Leather armour, wolf armour or leather horse armour in any colour**

```
%items% (dyed|painted) %color%
%color%[-| ]dyed %items%
```

Example:

```skript
give player leather chestplate dyed orange
```

**The colour of leather armour. Not set if it wasn't dyed** (can be changed)

```
[the] dye colo[u]r of %items%
%items%'[s] dye colo[u]r
```

Example:

```skript
set dye color of player's boots to red
```

**A number that resource packs use to give an item another look**

```
%items% with [custom] model data %number%
```

Example:

```skript
give player stick named "&bKey" with custom model data 5
```

**The number for resource packs. Not set if there is none** (can be changed)

```
[the] [custom] model data of %items%
%items%'[s] [custom] model data
```

Example:

```skript
if custom model data of player's tool is 5:
	send "That's the key"
```

**It works as before but looks like another item, or like a model of a resource pack**

```
%items% that look[s] like %item%
%items% with [item] model %text%
```

Example:

```skript
give player stick named "&cFake" that looks like diamond sword
```

**How many of it fit into one slot, 1 to 99**

```
%items% with [a] max[imum] stack size [of] %number%
```

Example:

```skript
give player 16 ender pearls with max stack size 64
```

**Without a tooltip nothing appears when the mouse is over it, good for the background of menus. Without details only the name and lore are shown, but no enchantments, damage and so on**

```
%items% (without|with (hidden|no)) tooltip
%items% (without|with (hidden|no)) details
```

Example:

```skript
set slot 0 of {_menu} to gray stained glass pane without tooltip
```

**What an item gives to someone who holds or wears it, as the game shows it: 2 health is one heart, and 4 attack speed is what a hand has. The item loses what it gave by itself, so name everything it should have**

```
%items% with %number% (attack damage|attack speed|armo[u]r toughness|armo[u]r|[max[imum]] health|knockback resistance|reach|luck)
```

Example:

```skript
give player diamond sword with 20 attack damage with 1.6 attack speed
```

**Puts a hidden mark on an item. Players can't see or fake it, so it is the best way to know the items of your scripts again**

```
%items% marked (as|with) %text%
```

Example:

```skript
give player blaze rod named "&6Fire wand" marked as "fire wand"
```

**The hidden mark of an item. Not set if it has none** (can be changed)

```
[the] [hidden] mark of %items%
%items%'[s] [hidden] mark
```

Example:

```skript
set mark of player's tool to "soulbound"
```

## Text

**Text stands in quotes. Between percent signs is something to put in. Write "" for a quote and %% for a percent sign**

```
"text with %expression%"
""
%%
```

Example:

```skript
send "%player% has 100%% ""health"""
```

**Colours and styles, as codes, names or any colour. Text that players wrote stays as it is, unless you write `coloured` before it**

```
&a &c &l ...
<green> <red> <bold> ...
&#ff8800
<#ff8800>
```

Example:

```skript
broadcast "<gold>Hello &lworld"
```

**Lets the colour change from letter to letter, between two or more colours. It stops at `</gradient>` or `</rainbow>`, at &r and at the end of the text. What is put in with % gets it, too. Write styles such as &l in front**

```
<gradient:#ff8800:#ffee00>text</gradient>
<gradient:red:gold:yellow>text</gradient>
<rainbow>text</rainbow>
```

Example:

```skript
broadcast "<gradient:#ff8800:#ffee00>Welcome, %player%!</gradient>"
```

### Text: things to do

**Replaces text in a variable or in the chat message**

```
replace [(all|every)|[the] first] %texts% in %objects% with %text% [with case sensitivity]
replace [(all|every)|[the] first] %texts% with %text% in %objects% [with case sensitivity]
(replace [with] regex|regex replace) %texts% (in %objects% with %text%|with %text% in %objects%)
```

Example:

```skript
replace all "duck" in message with "****"
```

### Text: conditions

**How does a text start?**

```
%texts% (start[s] with|(doesn't|does not|don't) start with) %texts%
```

Example:

```skript
if message starts with "!":
	cancel event
```

**How does a text end?**

```
%texts% (end[s] with|(doesn't|does not|don't) end with) %texts%
```

Example:

```skript
if message ends with "?":
	send "Good question"
```

**Does a text fit a regular expression?**

```
%texts% [partially] (match[es]|(doesn't|does not|don't) match) %texts%
```

Example:

```skript
if arg-1 matches "[a-z]+":
	send "Only letters"
```

**Only letters and digits?**

```
%texts% is alphanumeric
```

Example:

```skript
if arg-1 is alphanumeric:
	send "Fine"
```

**Is there a web address or the address of a server in it?**

```
%texts% (contain[s]|has|(doesn't|does not|don't|do not) contain) [a] (link|web address|url)[s]
```

Example:

```skript
on chat:
	if message contains a link:
		cancel event
		send "&cNo links, please"
```

**Are all of its letters big, or small?**

```
%texts% is [all] [in] (upper|lower) case
```

Example:

```skript
if message is in upper case:
	send "Don't shout"
```

### Text: values

**Turns the colour codes in a text, such as &a, into colours**

```
(colo[u]red|formatted) %texts%
(colo[u]r-|format-)%texts%
```

Example:

```skript
broadcast coloured message
```

**The same as the tags `<gradient>` and `<rainbow>`, for colours that are in variables. For more than two write a list**

```
%texts% (with|in) [a] [colo[u]r] gradient (from|of|between) %colors% [(to|and) %color%]
%texts% (with|in) rainbow [colo[u]rs]
```

Example:

```skript
send "Hello" in gradient from {_a} to {_b}
```

**Without colours**

```
(uncolo[u]red|unformatted|plain|strip[ped]) %texts%
(un|non)(colo[u]red|formatted) %texts%
```

Example:

```skript
log uncoloured {_text}
```

**Makes one text of many**

```
[the] (join|concat[enate]) of %objects% [(with|using|by) %text%]
(join|concat[enate]) %objects% [(with|using|by) [[the] delimiter] %text%]
```

Example:

```skript
send join {members::*} with ", "
```

**Cuts a text into a list**

```
[the] split %text% (at|using|by) [[the] delimiter] %text%
%text% split (at|using|by) [[the] delimiter] %text%
```

Example:

```skript
set {_words::*} to arg-1 split at " "
```

**How many letters a text has**

```
[the] length of %texts%
%texts%'[s] length
```

Example:

```skript
if length of arg-1 > 16:
	send "Too long"
```

**All in big or small letters**

```
%texts% in (upper|lower) case
(upper|lower) case %texts%
capitali(s|z)ed %texts%
```

Example:

```skript
send player's name in uppercase
```

**Every word starts with a big letter. With `strict` all other letters become small**

```
%texts% in [(lenient|strict)] (proper|title) case
[(lenient|strict)] (proper|title) case %texts%
```

Example:

```skript
send "hello world" in title case
```

**Words written together, as programmers do: helloWorld, HelloWorld, hello_world or hello-world**

```
%texts% in [(lenient|strict)] (camel|pascal) case
%texts% in [(lower|upper|capital|screaming)] (snake|kebab) case
```

Example:

```skript
send "hello world" in snake case
```

**A part of a text, by the numbers of its letters**

```
[the] (part|sub (text|string)) of %texts% (between|from) [(ind(ex|ices)|character[s])] %number% (and|to) [(index|character)] %number%
```

Example:

```skript
send substring of "Hello" from 2 to 4
```

**The start or end of a text**

```
[the] (first|last) [%number%] character[s] of %texts%
```

Example:

```skript
send first 3 characters of player's name
```

**Single letters of a text**

```
[the] character[s] (at|number) %numbers% (in|of) %text%
[the] %number%(st|nd|rd|th) character of %text%
```

Example:

```skript
send character at 1 of player's name
```

**The same text many times**

```
%texts% repeated %number% time[s]
```

Example:

```skript
send "-" repeated 20 times
```

**A text with parts replaced**

```
%texts% (with|where) [(all|every)] %texts% [(is|are)] replaced (with|by) %text%
```

Example:

```skript
send arg-1 with "bad" replaced by "***"
```

**Where a text is in another, 1 is the start**

```
[the] [first|last] (index|position) of %text% in %text%
```

Example:

```skript
set {_i} to index of "@" in {_mail}
```

**Goes on in the next line**

```
(nl|new line|line break)
```

Example:

```skript
broadcast "first line%nl%second line"
```

**Without spaces at the start and end**

```
trimmed %texts%
```

Example:

```skript
set {_x} to trimmed {_x}
```

**A text from the last to the first letter**

```
reversed text %text%
```

Example:

```skript
send reversed text "abc"
```

**Letters by chance**

```
[a] random [alphanumeric] (character|letter) (from|between) %text% (to|and) %text%
%number% random [alphanumeric] (character|letter)s (from|between) %text% (to|and) %text%
```

Example:

```skript
send "%join 5 random characters between "a" and "z"%"
```

**The number of the first letter in Unicode**

```
[the] code( point| position) of %text%
%text%'[s] code( point| position)
```

Example:

```skript
send "%codepoint of "A"%"
```

**The letter with a number in Unicode**

```
character (from|at|with) code( point| position) %number%
```

Example:

```skript
send character from codepoint 65
```

**A colour as six letters and digits**

```
[the] hex[adecimal] code of %colors%
%colors%'[s] hex[adecimal] code
```

Example:

```skript
send "<#%hex code of rgb(100, 10, 10)%>dark red"
```

**A colour from its code, with or without #**

```
[the] colo[u]r[s] (from|of) hex[adecimal] code[s] %texts%
```

Example:

```skript
set {_c} to color from hex code "#FFBBA7"
```

**How much of a colour is in another, from 0 to 255**

```
%colors%'[s] (red|green|blue) (value|component)
[the] (red|green|blue) (value|component) of %colors%
```

Example:

```skript
send "%red value of rgb(100, 0, 50)%"
```

**A new unique id**

```
[a] random uuid
```

Example:

```skript
set {_id} to random uuid
```

**Understands a text as something else. Not set if that is not possible**

```
%texts% parsed as [a[n]] ((number|integer|int|num)|player|(item|itemtype|item type|block)|(timespan|time span)|location|boolean|colo[u]r|entity type|game mode|world)
```

Example:

```skript
set {_n} to arg-1 parsed as number
```

**What gives text this colour**

```
[the] colo[u]r code of %colors%
```

Example:

```skript
send "%color code of {_color}%Hello"
```

**A colour**

```
[the] %color% colo[u]r
```

Example:

```skript
set {_c} to red color
```

**A bar made of symbols, for the action bar, a sidebar or a name. It has 20 symbols, green for what is done and gray for the rest, if nothing else is said**

```
[a] progress bar (of|for) %number% [out] of %number% [with %number% [(symbols|parts|bars)]] [(in|with) %color% and %color%] [using %text%]
```

Example:

```skript
send action bar "%progress bar of player's health out of 10 with 10 symbols in red and dark gray using "❤"%"
```

**With spaces in front, so that it stands in the middle of the chat. It is right for the usual size of the chat**

```
(centred|centered) %texts%
%texts% (centred|centered) [in chat]
```

Example:

```skript
send centred "&6&lWELCOME" to player
```

**Letters that look like small capitals**

```
%texts% in small (caps|capitals|letters)
small caps %texts%
```

Example:

```skript
set title of player's sidebar to "&e%"my server" in small caps%"
```

**Makes several lines of a long text, without cutting words. Good for the lore of items**

```
%texts% wrapped (at|after) %number% [(characters|letters)]
```

Example:

```skript
set lore of player's tool to {_story} wrapped after 30 characters
```

**Cuts a text that is too long and puts three dots or something else at its end**

```
%texts% shortened to %number% [(characters|letters)] [with %text%]
```

Example:

```skript
send "%message shortened to 20 characters%"
```

**Adds spaces or something else until the text is long enough, at its end or on the left**

```
%texts% (padded|filled up) to %number% [(characters|letters)] [with %text%] [on the left]
```

Example:

```skript
send "%{_name} padded to 12 characters with "."%%{_price}%"
```

**How often a text stands in another one. Upper and lower case are the same**

```
[the] occurrences of %text% in %texts%
```

Example:

```skript
if occurrences of "!" in message > 5:
	cancel event
```

**The text up to something, or from there on. Not set if it isn't in the text**

```
[the] part of %text% (before|after) [the last] %text%
```

Example:

```skript
set {_name} to part of arg-1 before ":"
```

**The words of a text as a list**

```
[the] words of %texts%
%texts%'[s] words
```

Example:

```skript
loop words of message:
	if {swear words::*} contains loop-value:
		cancel event
```

**How many of the letters are capitals, from 0 to 100. Against people who shout**

```
[the] share of capital letters in %text%
```

Example:

```skript
if share of capital letters in message > 70:
	set message to message in lower case
```

## If, loops and waiting

**Runs `then:` if at least one of the conditions below is true**

```
if (any|at least one [of])
if any of
```

Example:

```skript
if any:
	player is sneaking
	player is flying
then:
	send "hi"
```

**Runs `then:` if all conditions below are true**

```
if [all]
```

Example:

```skript
if all:
	player is sneaking
	player is on ground
then:
	send "hi"
```

**Runs the lines below only if something is true**

```
if <.+>
```

Example:

```skript
if player is op:
	send "Hello boss"
else if player has permission "vip":
	send "Hello VIP"
else:
	send "Hello"
```

**Another try: one of the conditions below it must be true**

```
else if (any|at least one [of])
```

Example:

```skript
if {_x} is 1:
	send "one"
else if any:
	{_x} is 2
	{_x} is 3
then:
	send "two or three"
```

**Another try: all conditions below it must be true**

```
else if [all]
```

Example:

```skript
if {_x} is 1:
	send "one"
else if all:
	{_x} > 1
	{_x} < 9
then:
	send "some"
```

**Another try if the `if` before was not true**

```
else if <.+>
```

Example:

```skript
if {_x} is 1:
	send "one"
else if {_x} is 2:
	send "two"
```

**Runs if nothing before was true**

```
else
```

Example:

```skript
if {_x} is 1:
	send "one"
else:
	send "something else"
```

**What to do if the conditions of the `if any:` or `if all:` before are true**

```
then [run]
```

Example:

```skript
if any:
	player is op
	player has permission "vip"
then:
	send "Welcome"
```

**Repeats something. `loop-number` is the number of the round**

```
loop %number% time[s]
```

Example:

```skript
loop 3 times:
	send "Round %loop-number%"
```

**Goes through a list and puts index and value into variables**

```
(loop|for [each]) %object%[,] %object% in %objects%
for index %object%, value %object% in %objects%
for key %object%, value %object% in %objects%
(loop|for [each]) (key|index) %object% and value %object% in %objects%
```

Example:

```skript
for {_index}, {_value} in {list::*}:
	send "%{_index}% = %{_value}%"
```

**Goes through a list and puts each value into a variable**

```
(loop|for) [each] %object% in %objects%
for [each] value %object% in %objects%
```

Example:

```skript
for each {_player} in all players:
	heal {_player}
```

**Goes through players, numbers, blocks or a list. Inside, `loop-value` is the current one; `loop-player`, `loop-block` and so on work too, `loop-index` is the place in a list. With loops inside each other, `loop-value-1` belongs to the outer one**

```
loop %objects%
```

Example:

```skript
loop all players:
	send "Hi %loop-player%" to loop-player
```

**Like `while`, but runs at least once**

```
do while <.+>
```

Example:

```skript
do while {_x} < 5:
	add 1 to {_x}
```

**Repeats as long as something is true. Don't forget a way out, or a `wait`**

```
while <.+>
```

Example:

```skript
while {_x} < 5:
	add 1 to {_x}
	wait 1 second
```

### If, loops and waiting: things to do

**The player can use the command again at once**

```
(cancel|reset) [the] [command] cooldown
```

Example:

```skript
command /home:
	cooldown: 1 minute
	trigger:
		if {home::%player%} is not set:
			cancel the cooldown
			stop
		teleport player to {home::%player%}
```

**Goes on with the next round of the loop**

```
continue [this loop|[the] [current] loop]
continue [the] %number%(st|nd|rd|th) loop
```

Example:

```skript
loop 5 times:
	if loop-number is 3:
		continue
	send "%loop-number%"
```

**Leaves a loop or section**

```
(exit|stop) [a|the|this|current] loop
(exit|stop) loop
(exit|stop) %number% (loop|section|conditional)[s]
(exit|stop) all (loop|section|conditional)s
(exit|stop) [a|the|this|current] (section|conditional)
break
```

Example:

```skript
loop all players:
	if loop-player is op:
		stop loop
```

**Ends the event, command or function here**

```
(exit|stop) [[the] trigger]
```

Example:

```skript
if player isn't op:
	stop
```

**Ends a function and gives a value back**

```
return %objects%
```

Example:

```skript
function double(n: number) :: number:
	return {_n} * 2
```

**Waits until something is true. The time is the longest it waits**

```
wait (until|while) <.+> for %timespan%
(wait|halt) (until|while) <.+>
```

Example:

```skript
wait until player is on ground for 10 seconds
```

**Waits before it goes on. Other things go on meanwhile; an event can't be cancelled any more afterwards**

```
(wait|halt) [for] %timespan%
```

Example:

```skript
wait 2 seconds
```

**Does something only if a condition is true**

```
<.+> if <.+>
```

Example:

```skript
give player diamond if player is op
```

## Events

### Events: things to do

**Stops what is about to happen, or allows it again. Not every event can be cancelled**

```
(cancel|uncancel) [the] event
```

Example:

```skript
on break:
	if player isn't op:
		cancel event
```

**A broken block or someone who dies leaves nothing behind**

```
(cancel|clear|delete) [the] drops [of (items|([e]xp|experience[s]))]
(cancel|clear|delete) [the] (item|([e]xp|experience)) drops
(cancel|clear|delete) [the] (drops|items) of [the] [event-](block|victim|dead|mob|entity|player)
drop nothing
```

Example:

```skript
on death of zombie:
	drop nothing
```

**A player who dies keeps items and experience**

```
(keep [the] inventory|set keep inventory to true)
keep [the] (items|drops|experience[s]|xp)
keep [the] (inventory|items|drops) and [the] (experience[s]|xp)
```

Example:

```skript
on death of player:
	keep inventory
```

**Nobody sees the message**

```
(hide|clear|delete) [the] (join|quit|leave|death) message
```

Example:

```skript
on join:
	clear join message
```

### Events: conditions

**Did a script cancel it before?**

```
[the] event is cancel[l]ed
```

Example:

```skript
if event is cancelled:
	stop
```

### Events: values

**What Tab shows for an argument of a command, below `suggestions:`. The arguments before it are known there already. Without this, suggestions fit the type of the argument** (can be changed)

```
[the] [command] (suggestions|tab completions) (of|for) %objects%
%objects%'[s] [command] (suggestions|tab completions)
```

Example:

```skript
command /warp <text>:
	suggestions:
		set suggestions of arg-1 to "spawn", "shop" and "arena"
	trigger:
		send "Off to %arg-1%"
```

**The number of a slot**

```
[the] index of %slots%
%slots%'[s] index
```

Example:

```skript
if index of event-slot is 13:
	send "Middle"
```

## Queues and functions by name

### Queues and functions by name: things to do

**Runs a function that was found by its name. Values joined with `and` are one argument each**

```
(run|execute) %function% [with arg[ument][s] %objects%]
```

Example:

```skript
run function named "reward" with arguments player and 5
```

### Queues and functions by name: values

**A list in one value. What you ask for with `first element of`, `last 3 elements of` and so on is taken out of it. Good for things to do one after another**

```
[a] [new] queue [(of|with) %objects%]
```

Example:

```skript
set {jobs} to a new queue of "stone" and "iron"
add "gold" to {jobs}
send "%first element of {jobs}%"
```

**The first or last value of a queue. Reading takes it out, `add` puts something there** (can be changed)

```
[the] (start|end) of %queue%
```

Example:

```skript
add "first of all" to the start of {jobs}
send "%end of {jobs}%"
```

**All values of a queue as a list; they stay in the queue**

```
(de|un)queued %queue%
unrolled %queue%
```

Example:

```skript
loop unrolled {jobs}:
	send "%loop-value%"
```

**Functions as values, to run them later with `run`. Without that name it is not set**

```
[(the|a)] function [named] %text% [(in|from) %script%]
[the] functions [named] %texts% [(in|from) %script%]
[(all [[of] the]|the)] functions (in|from) %script%
```

Example:

```skript
set {_f} to the function named "max"
set {_x} to result of {_f} with arguments 5 and 7
```

**Runs a function that was found by its name and gives what it returns**

```
[the] result[s] of [(running|executing)] %function% [with arg[ument][s] %objects%]
```

Example:

```skript
send "%result of function named "min" with arguments 3 and 2%"
```

## Chat, titles and sounds

### Chat, titles and sounds: things to do

**Sends text to someone. Without `to` it goes to the player of the event or command**

```
(message|send [message[s]]) %objects% [to %players/console%]
(tell|msg) %players/console% %texts%
```

Example:

```skript
send "&aHello %player%!" to player
```

**Sends text to everyone**

```
(broadcast|announce) %objects% [(to|in) %worlds%]
```

Example:

```skript
broadcast "&6%player% found a diamond!"
```

**Shows text above the hotbar**

```
send [the] action bar [with text] %object% [to %players%]
set [the] action bar of %players% to %object%
```

Example:

```skript
send action bar "&a+5 coins" to player
```

**Shows big text in the middle of the screen. Gourd always fades in and out in the same time**

```
(send|show) [a] title %object% [(with|and) subtitle %object%] [to %players%] [for %timespan%] [with fade[ ]in %timespan%] [[and] [with] fade[ ]out %timespan%]
(send|show) [a] title %object% [(with|and) subtitle %object%] for %timespan% to %players%
(send|show) [a] sub title %object% [to %players%] [for %timespan%] [with fade[ ]in %timespan%] [[and] [with] fade[ ]out %timespan%]
```

Example:

```skript
send title "&6Welcome" with subtitle "&7Have fun" to player for 3 seconds
```

**Takes the title away**

```
(clear|reset|delete) [the] title[s] of %players%
(clear|reset|delete) %players%'[s] title[s]
```

Example:

```skript
clear title of player
```

**Moves the chat out of sight**

```
(clear|reset) [the] chat of %players%
clear %players%'[s] chat
```

Example:

```skript
clear chat of player
```

**Plays a sound for players or at a place. Both `ENTITY_PLAYER_LEVELUP` and `entity.player.levelup` work**

```
play sound[s] %texts/sounds% [(in|from) [the] <.+> category] [(at|with) volume %number%] [(and|at|with)] [pitch %number%] to %players%
play sound[s] %texts/sounds% [(in|from) [the] <.+> category] [(at|with) volume %number%] [(and|at|with)] [pitch %number%] (at|for) %locations%
play sound[s] %texts/sounds% [(at|with) volume %number%] [(and|at|with)] [pitch %number%] at %location% (for|to) %players%
play sound[s] %texts/sounds% [with] [volume %number%] [and] [pitch %number%] [to %players%]
```

Example:

```skript
play sound "entity.player.levelup" with volume 1 and pitch 2 to player
```

**Lets a player say something in chat**

```
(make|let|force) %players% [to] (say|send [the] message[s]) %texts%
force %players% to (say|send [the] message[s]) %texts%
```

Example:

```skript
make player say "I am here"
```

**Runs a command, as the console or as a player**

```
[execute] [the] [console] command[s] %texts% as [the] console
[execute] [the] console command[s] %texts%
(execute|run) [the] command[s] %texts% [by %players/console%]
(make|let) %players/console% [to] (execute|run) [the] command[s] %texts%
[execute] [the] %players/console% [to] (execute|run) [the] command[s] %texts%
[execute] [the] %players/console% command[s] %texts%
(execute|run) [the] command[s] %texts% as %players/console%
(make|let|force) [the] %players/console% [to] (execute|run) [the] [command[s]] %texts%
```

Example:

```skript
execute console command "/give %player% diamond"
```

**Writes to the server's log, or to a file in plugins/skript/logs**

```
log %texts% [(to|in) [file[s]] %texts%]
```

Example:

```skript
log "%player% opened the vault" to file "vault"
```

**Shows a written book. Not possible in Gourd yet, so the lore of the item is sent as text**

```
open book %item% (to|for) %players%
show book %item% to %players%
```

Example:

```skript
open book player's tool to player
```

**Ends sounds**

```
stop [playing] (all sound[s]|sound[s] %texts%) [[in] [the] %text% category] [(from playing to|for) %players%]
```

Example:

```skript
stop sound "block.chest.open" for player
```

## Side board and tab list

### Side board and tab list: things to do

**Takes the board away**

```
(clear|wipe|delete|remove|reset|hide) [the] (score board|side bar) (of|for|from) %players%
(clear|wipe|delete|remove|reset|hide) %players%'[s] (score board|side bar)
```

Example:

```skript
clear scoreboard of player
```

**Header and footer at once**

```
set [the] tab list header to %texts% and footer to %texts% for %players%
set [the] (tab list|tab) header and footer (of|for) %players% to %texts% and %texts%
```

Example:

```skript
set tab list header to "&6Hello" and footer to "&7Bye" for all players
```

### Side board and tab list: values

**The title of the board at the right side. Every player has an own board** (can be changed)

```
[the] (score board|side bar) title of %players%
%players%'[s] (score board|side bar) title
```

Example:

```skript
set title of player's scoreboard to "&6&lMy Server"
```

**Other words for the title** (can be changed)

```
[the] (title|name) of %players%'[s] (score board|side bar)
[the] (title|name) of [the] (score board|side bar) (of|for) %players%
```

Example:

```skript
set title of sidebar of player to "&6Stats"
```

**A line of the board, 1 at the top to 15** (can be changed)

```
[the] line %number% (of|on|in) %players%'[s] (score board|side bar)
[the] line %number% (of|on|in) [the] (score board|side bar) (of|for) %players%
[the] (score board|side bar) line %number% (of|for) %players%
```

Example:

```skript
set line 1 of player's scoreboard to "&fMoney: &a%{money::%player%}%"
```

**All lines of the board at once** (can be changed)

```
[(all [[of] the]|the)] lines of %players%'[s] (score board|side bar)
[(all [[of] the]|the)] lines of [the] (score board|side bar) (of|for) %players%
[the] (score board|side bar) lines of %players%
```

Example:

```skript
set lines of player's scoreboard to "&7Hello", "" and "&aplay.example.com"
```

**A line with a number; the biggest is on top** (can be changed)

```
[the] score [of] %text% (in|on|of) [the] (score board|side bar) (of|for) %players%
[the] score [of] %text% (in|on|of) %players%'[s] (score board|side bar)
```

Example:

```skript
set score "&aKills" in sidebar of player to {kills::%player%}
```

**Text above or below the list of players (Tab key). Several texts become several lines** (can be changed)

```
[the] (player|tab) list (footer|header) [text|message] of %players%
%players%'[s] (player|tab) list (footer|header) [text|message]
```

Example:

```skript
set player list header of player to "&6My Server"
```

**The same in other words** (can be changed)

```
[the] (footer|header) of %players%'[s] (tab|player) list
%players%'[s] (tab|player) list'[s] (footer|header)
```

Example:

```skript
set the header of player's tab list to "&bHi"
```

**The name in the list of players** (can be changed)

```
[the] (player|tab) list name[s] of %players%
%players%'[s] (player|tab) list name[s]
```

Example:

```skript
set tab list name of player to "&c[Admin] &f%player%"
```

## Boss bars

### Boss bars: things to do

**Makes a bar at the top of the screen. The new one is `last created boss bar`; keep it in a variable** (lines below it can change it)

```
(create|make) [a] [new] [%color%] boss bar [(with title|titled|named|with name)] [%text%] [for %players%]
(show|send) [a] [%color%] boss bar [(with title|titled|named)] %text% to %players%
```

Example:

```skript
create red boss bar titled "&cDragon" for all players
set {-bar} to last created boss bar
```

**Shows a bar to players**

```
(add|show) [boss bar] %bossbars% to %players%
(add|show) %players% to [the] [boss bar] %bossbars%
```

Example:

```skript
show {-bar} to player
```

**Hides a bar**

```
(remove|hide) [boss bar] %bossbars% from %players%
```

Example:

```skript
hide {-bar} from player
```

**Removes a bar for good**

```
(delete|remove|destroy) [the] boss bar %bossbars%
```

Example:

```skript
delete boss bar {-bar}
```

**The colour of a bar: pink, blue, red, green, yellow, purple or white**

```
set [the] (boss bar|bar) colo[u]r of %bossbars% to %color%
set %bossbars%'[s] (boss bar|bar) colo[u]r to %color%
```

Example:

```skript
set boss bar color of {-bar} to green
```

**Lines divide the bar. The game can do 6, 10, 12 and 20 parts, the nearest is taken; 1 is a bar without lines**

```
(split|divide) [the] [boss bar] %bossbars% into %number% (part|segment)[s]
```

Example:

```skript
split {-bar} into 10 parts
```

**Shows a bar to everyone, also to those who join later, or takes it away from all**

```
always show [the] [boss bar] %bossbars%
stop showing [the] [boss bar] %bossbars%
```

Example:

```skript
always show {-bar}
```

### Boss bars: values

**The newest boss bar**

```
[the] [last[ly]] (created|made) boss bar
```

Example:

```skript
set {-bar} to last created boss bar
```

**The text of a bar** (can be changed)

```
[the] ((boss bar|bar) (title|name)|title) of %bossbars%
%bossbars%'[s] ((boss bar|bar) (title|name)|title)
```

Example:

```skript
set title of {-bar} to "&aNew text"
```

**How full a bar is, from 0 to 100** (can be changed)

```
[the] [(boss bar|bar)] (progress|percentage) of %bossbars%
%bossbars%'[s] [(boss bar|bar)] (progress|percentage)
```

Example:

```skript
set progress of {-bar} to 50
```

## Hidden players

### Hidden players: things to do

**Others don't see a player any more, also not in the tab list. It ends when one of them leaves. Without `from` it is for everyone, also for those who join later**

```
hide %players% (from|for) %players%
hide %players%
```

Example:

```skript
hide player from all players
```

**Shows hidden players again**

```
(reveal|unhide|show) %players% (to|for|from) %players%
(reveal|unhide) %players%
```

Example:

```skript
reveal player to all players
```

### Hidden players: conditions

**Is a player shown to another, or hidden by a script? What stands between them doesn't matter, see `line of sight` for that**

```
%players% can see %players%
%players% is (visible|invisible) (to|for) %players%
```

Example:

```skript
if player can see {boss}:
	send "There"
```

### Hidden players: values

**The players that someone can't see because of a script**

```
[(all [[of] the]|the)] hidden players (of|for) %players%
[(all [[of] the]|the)] players hidden (from|for|by) %players%
```

Example:

```skript
reveal hidden players of player to player
```

## Players

### Players: things to do

**Fills the food bar**

```
feed [the] %players% [by %number% [beef[s]] [bar[s]]]
```

Example:

```skript
feed player
```

**Allows or forbids flying**

```
(allow|enable) (fly|flight) (for|to) %players%
(disallow|disable) (fly|flight) (for|to) %players%
allow %players% to fly
```

Example:

```skript
enable flight for player
```

**Lets players fly or land**

```
(force|make) %players% [to] stop fl(y|ying)
(force|make) %players% [to] [start] fl(y|ying)
```

Example:

```skript
make player fly
```

**Presses the respawn button for them**

```
force %players% to respawn
respawn %players%
```

Example:

```skript
force player to respawn
```

**Where players come back after they died, as if they had slept there**

```
set [the] (respawn|bed) (point|location|place) of %players% to %location%
set %players%'[s] (respawn|bed) (point|location|place) to %location%
```

Example:

```skript
set respawn point of player to player's location
```

**Gives or takes an advancement of the game, such as `story/mine_diamond`**

```
(grant|give) [the] advancement %text% to %players%
(revoke|take) [the] advancement %text% from %players%
```

Example:

```skript
grant advancement "story/mine_diamond" to player
```

**Shows recipes in the recipe book of players, or hides them**

```
(unlock|lock) [the] recipe[s] [(of|for)] %items% (of|for) %players%
(unlock|lock) all recipes (of|for) %players%
```

Example:

```skript
unlock all recipes for player
```

**Sends players to another server. It must allow this: `accepts-transfers=true` on servers in Java**

```
(transfer|connect) %players% to [the] [server] %text% [(on|with) [the] port %number%]
```

Example:

```skript
transfer player to "lobby.example.com"
```

### Players: conditions

**Is someone on the server?**

```
%players% is (online|offline|connected)
```

Example:

```skript
if {_friend} is online:
	send "Hi" to {_friend}
```

**Were they here before?**

```
%players% has [already] played [on (this|the) server] (before|already)
```

Example:

```skript
if player has played before:
	send "Welcome back"
```

**Are they an operator?**

```
%players% is [a[n]] op[erator][s]
%players% is [a] server op[erator][s]
```

Example:

```skript
if player is op:
	send "Boss"
```

**Do they sneak?**

```
%players% is (sneaking|crouching)
```

Example:

```skript
if player is sneaking:
	cancel event
```

**Do they run?**

```
%players% is sprinting
```

Example:

```skript
if player is sprinting:
	send "Fast"
```

**Do they fly?**

```
%players% is flying
```

Example:

```skript
if player is flying:
	make player stop flying
```

**Are they allowed to fly?**

```
%players% can fly
```

Example:

```skript
if player can fly:
	send "Up you go"
```

### Players: values

**Everyone online**

```
[(all [[of] the]|the)] [online] players
every[one| player]
```

Example:

```skript
send "Hi" to all players
```

**Everyone in a world**

```
[(all [[of] the]|the)] [online] players in [world[s]] %worlds%
```

Example:

```skript
loop all players in world "world_nether":
	send "Hot here" to loop-player
```

**All operators who are online**

```
[(all [[of] the]|the)] op[erator][s]
```

Example:

```skript
send "Help needed" to all ops
```

**How many are online**

```
[the] [online] player (count|amount|number)
[the] (amount|number|size|count) of [all] [the] [online] players
```

Example:

```skript
send "%player count% online"
```

**Everyone who was here before, also those online**

```
[(all [[of] the]|the)] offline players
```

Example:

```skript
send "%size of offline players% players have been here"
```

**How many can be online, as the option max_players in plugins/skript/config.toml says**

```
[the] max[imum] [number of] player[s] [(count|amount|number)]
```

Example:

```skript
send "%player count%/%max players%"
```

**Someone by name. Offline players must have been here before**

```
[the] offline player %text%
[the] player %text%
```

Example:

```skript
send "%offline player "Notch"%"
```

**A player from a unique id**

```
player[s] from %texts%
```

Example:

```skript
set {_p} to player from {_uuid}
```

**The name in chat and in the tab list, or over a mob** (can be changed)

```
[the] (display|nick|chat|custom) name[s] of %players/entities%
%players/entities%'[s] (display|nick|chat|custom) name[s]
```

Example:

```skript
set display name of player to "&cBoss"
```

**Text before or after the name in chat** (can be changed)

```
[the] [chat] (suffix|prefix) of %players%
%players%'[s] [chat] (suffix|prefix)
```

Example:

```skript
set prefix of player to "&7[VIP] "
```

**The unique id**

```
[the] uuid[s] of %players/entities%
%players/entities%'[s] uuid[s]
```

Example:

```skript
send uuid of player
```

**How slow the connection is, in milliseconds**

```
[the] ping of %players%
%players%'[s] ping
```

Example:

```skript
send "Your ping: %player's ping%"
```

**The address they come from**

```
[the] IP[s][( |-)address[es]] of %players%
%players%'[s] IP[s][( |-)address[es]]
```

Example:

```skript
log "%player%: %IP of player%"
```

**The language of their game**

```
[the] [([currently] selected|current)] [game] (language|locale) [setting] of %players%
%players%'[s] [([currently] selected|current)] [game] (language|locale) [setting]
```

Example:

```skript
if player's language is "de_de":
	send "Hallo"
```

**What their game calls itself, such as vanilla or fabric**

```
[the] client brand of %players%
%players%'[s] client brand
```

Example:

```skript
send client brand of player
```

**Survival, creative, adventure or spectator** (can be changed)

```
[the] game mode of %players%
%players%'[s] game mode
```

Example:

```skript
set player's gamemode to creative
```

**How full they are, from 0 to 10 in steps of a half, like the hearts** (can be changed)

```
[the] (food|hunger)[ (level|met(er|re)|bar)] [of %players%]
%players%'[s] (food|hunger)[ (level|met(er|re)|bar)]
```

Example:

```skript
set player's food level to 10
```

**How long the food lasts** (can be changed)

```
[the] saturation of %players%
%players%'[s] saturation
```

Example:

```skript
set saturation of player to 5
```

**The level of experience** (can be changed)

```
[the] ([xp|exp[erience]] level|level)[s] of %players%
%players%'[s] ([xp|exp[erience]] level|level)[s]
```

Example:

```skript
add 1 to level of player
```

**How full the experience bar is, from 0 to 1** (can be changed)

```
[the] level progress of %players%
%players%'[s] level progress
```

Example:

```skript
set level progress of player to 0.5
```

**All experience points together** (can be changed)

```
[the] [total] (experience|exp|xp) [points] of %players%
%players%'[s] [total] (experience|exp|xp) [points]
```

Example:

```skript
add 100 to player's experience
```

**Can they fly?** (can be changed)

```
[the] fl(y[ing]|ight) (mode|state) of %players%
%players%'[s] fl(y[ing]|ight) (mode|state)
```

Example:

```skript
set flight mode of player to true
```

**How fast they are. 0.2 is normal for walking, 0.1 for flying; 1 is the most** (can be changed)

```
[the] (walk[ing]|fl(y[ing]|ight)) speed of %players%
%players%'[s] (walk[ing]|fl(y[ing]|ight)) speed
```

Example:

```skript
set walk speed of player to 0.4
```

**The selected slot, from 0 to 8** (can be changed)

```
[the] [([currently] selected|current)] hotbar slot[s] of %players%
%players%'[s] [([currently] selected|current)] hotbar slot[s]
```

Example:

```skript
set hotbar slot of player to 0
```

**When they joined the last time**

```
[the] last login of %players%
%players%'[s] last login
```

Example:

```skript
send "Last seen %last login of {_p}%"
```

**When they joined for the first time**

```
[the] first login of %players%
%players%'[s] first login
```

Example:

```skript
send "Here since %first login of player%"
```

**Who hit someone last**

```
[the] last attacker of %entity%
%entity%'[s] last attacker
```

Example:

```skript
send "%last attacker of player%"
```

**Gourd has no money of its own; this is the variable {money::%player%}** (can be changed)

```
[the] (money|balance|[bank] account) of %players%
%players%'[s] (money|balance|[bank] account)
```

Example:

```skript
add 50 to player's balance
```

**How long someone hasn't moved, looked around, written or used a command**

```
[the] (idle|afk) time of %players%
%players%'[s] (idle|afk) time
```

Example:

```skript
loop all players:
	if idle time of loop-player > 10 minutes:
		kick loop-player due to "You were away"
```

**Through whose eyes someone in spectator mode looks. Set it to let them do so, delete it to end it** (can be changed)

```
[the] spectat(or|ed|ing) (target|entity) of %players%
%players%'[s] spectat(or|ed|ing) (target|entity)
```

Example:

```skript
set spectator target of player to {-boss}
```

**How much an operator may do, from 1 to 4. It is 0 for everybody else**

```
[the] op[erator] level of %players%
%players%'[s] op[erator] level
```

Example:

```skript
if op level of player >= 3:
	send "You may stop the server"
```

**The exact place someone looks at, up to 100 blocks away: on a block or on a mob**

```
[the] target[ed] (point|spot|location) of %players%
%players%'[s] target[ed] (point|spot|location)
```

Example:

```skript
draw 20 flame particles at target point of player
```

**Which side of a block someone looks at: up, down, north, south, west or east**

```
[the] target[ed] [block] (face|side) of %players%
%players%'[s] target[ed] [block] (face|side)
```

Example:

```skript
if target block face of player is "up":
	send "That's the top"
```

## Permissions, kick and ban

### Permissions, kick and ban: things to do

**Gives a permission for good; it is written to plugins/permissions.toml**

```
(grant|give) [the] permission[s] %texts% to %players%
(grant|give) %players% [the] permission[s] %texts%
```

Example:

```skript
give permission "skript.vip" to player
```

**Takes a permission away**

```
(revoke|take|remove) [the] permission[s] %texts% from %players%
```

Example:

```skript
revoke permission "skript.vip" from player
```

**Makes someone an operator, or takes it away**

```
[de]op %players%
```

Example:

```skript
op {_player}
```

**Throws someone out**

```
kick %players% [(by reason of|because [of]|on account of|due to|for|with reason) %text%]
```

Example:

```skript
kick player due to "&cNo spam"
```

**Bans the address of someone**

```
(IP(-| |)ban|ban IP[s] of) %players% [(by reason of|because [of]|on account of|due to|with reason) %text%]
```

Example:

```skript
ip-ban player
```

**Bans someone by name. With a time the ban ends by itself**

```
ban %texts/players% [(by reason of|because [of]|on account of|due to|with reason) %text%] [for %timespan%]
ban and kick %texts/players% [(by reason of|because [of]|on account of|due to) %text%] [for %timespan%]
```

Example:

```skript
ban player due to "griefing" for 3 days
```

**Ends a ban**

```
(unban|pardon) %texts/players%
```

Example:

```skript
unban "Notch"
```

**Changes who may join while the whitelist is on**

```
add %players% to [the] white list
remove %players% from [the] white list
```

Example:

```skript
add {_player} to whitelist
```

**Switches the whitelist**

```
(enable|turn on) [the] white list
(disable|turn off) [the] white list
```

Example:

```skript
enable whitelist
```

### Permissions, kick and ban: conditions

**Do they have a permission?**

```
%players/console% has [the] permission[s] %texts%
```

Example:

```skript
if player has permission "skript.vip":
	send "VIP"
```

**Did a script ban them? Bans and pardons typed as commands aren't seen**

```
%texts/players% is banned
```

Example:

```skript
if player is banned:
	send "How did you get in?"
```

## Mobs and health

### Mobs and health: things to do

**Makes mobs appear. Lines below it can change the mob: there it is `event-entity`. Afterwards it is `last spawned entity`** (lines below it can change it)

```
(spawn|summon) %number% [of] %entitytypes% [%direction% %locations%]
(spawn|summon) %entitytypes% [%direction% %locations%]
```

Example:

```skript
spawn a zombie at player's location:
	set display name of event-entity to "&cBoss"
	set max health of event-entity to 50
```

**Text that floats in the air. Change it with `set display name of ... to`, remove it with `delete`** (lines below it can change it)

```
(create|spawn) [a] hologram [(with [the] text|named|with name)] %texts% [%direction% %locations%]
```

Example:

```skript
create hologram "&6Welcome" above player
set {hologram} to last spawned entity
```

**Shoots an arrow, snowball, fireball and so on where someone looks**

```
(shoot|launch|fire) [a[n]] %entitytype% [from %entities/locations%] [(at|with) (speed|velocity) %number%]
(make|let) %entities/locations% (shoot|launch|fire) [a[n]] %entitytype% [(at|with) (speed|velocity) %number%]
```

Example:

```skript
make player shoot an arrow with speed 3
```

**Kills mobs or players**

```
kill %entities%
```

Example:

```skript
kill all zombies in radius 10 of player
```

**Takes health away, in hearts**

```
(damage|hurt) %entities% by %number% [heart[s]] [(because of|by) %entity%]
(make|let) %entity% (damage|hurt) %entities% by %number% [heart[s]]
```

Example:

```skript
damage player by 2 hearts
```

**Gives health back, all of it or some hearts**

```
heal %entities% [by %number% [heart[s]]]
```

Example:

```skript
heal player by 3 hearts
```

**Lets someone burn, 8 seconds if no time is given**

```
(set fire to|ignite) %entities% [for %timespan%]
(set|light) %entities% on fire [for %timespan%]
```

Example:

```skript
ignite player for 3 seconds
```

**Puts out the fire**

```
extinguish %entities%
```

Example:

```skript
extinguish player
```

**Gives a potion effect. Without a time it lasts 15 seconds**

```
(apply|grant) [potion of] %potion effect types% [potion] [[[of] tier] %number%] to %entities% [for %timespan%]
(affect|afflict) %entities% with [[potion of] %potion effect types%] [potion] [[[of] tier] %number%] [for %timespan%]
give %entities% [potion of] %potion effect types% [potion] [[[of] tier] %number%] for %timespan%
```

Example:

```skript
apply speed 2 to player for 30 seconds
```

**Ends some effects**

```
(remove|clear) %potion effect types% from [the] [active] potion effects (of|on) %entities%
```

Example:

```skript
remove speed and night vision from the potion effects of player
```

**Ends all effects**

```
(remove|clear|delete) [all [[of] the]] potion effects (from|of) %entities%
(remove|clear|delete) [all [[of] the]] %entities%'[s] potion effects
```

Example:

```skript
remove all potion effects from player
```

**Ends an effect**

```
(remove|clear) [potion of] %potion effect types% [potion] [effect] from %entities%
```

Example:

```skript
remove speed from player
```

**Poisons someone**

```
poison %entities% [for %timespan%]
```

Example:

```skript
poison player for 5 seconds
```

**Ends poison**

```
(cure|unpoison) %entities% [(from|of) poison]
```

Example:

```skript
cure player
```

**Hides someone; armour can still be seen**

```
(make|turn) %entities% (invisible|visible)
```

Example:

```skript
make player invisible
```

**A shining outline that can be seen through walls**

```
(make|let) %entities% [(not|stop)] glow[ing]
(make|let) %entities% stop glowing
```

Example:

```skript
make target entity glow
```

**Lets mobs make no sounds**

```
(silence|unsilence) %entities%
make %entities% [not] silent
```

Example:

```skript
silence last spawned entity
```

**Does it fall?**

```
(enable|disable) gravity (of|for) %entities%
set gravity of %entities% to (true|on|(false|off))
set gravity of %entities% (on|off)
```

Example:

```skript
disable gravity of last spawned entity
```

**Mobs with a name always show it in Gourd; hiding removes the name**

```
(show|hide) [the] (custom|display) name of %entities%
```

Example:

```skript
hide custom name of last spawned entity
```

**Puts someone on something**

```
(make|let|force) %entities% [to] (ride|mount) [(in|on)] %entity%
```

Example:

```skript
make player ride target entity
```

**Lets someone get off**

```
(make|let|force) %entities% [to] (dismount|(dismount|leave) [(from|of)] (any|the[ir]|his|her|a) vehicle[s])
(eject|dismount) %entities%
```

Example:

```skript
make player dismount
```

**Puts on armour, or into the hand**

```
equip %entities% with %items%
make %entities% wear %items%
```

Example:

```skript
equip last spawned entity with diamond helmet and iron sword
```

**Makes animals, villagers and zombies young or old**

```
make %entities% [(a|an)] (baby|child|(adult|grown up))
```

Example:

```skript
make last spawned entity a baby
```

**Makes animals the pets of someone, or wild again. Without a name it is for the player of the event**

```
(tame|domesticate) %entities% [(for|to) %player%]
(untame|undomesticate) %entities%
```

Example:

```skript
tame last spawned entity for player
```

**Changes what mobs and players are able to do. The scale is how big someone is, 1 is normal; a jump strength of 0.42 is a player's, a step height of 1 climbs blocks without jumping. Players keep it until it is reset. Operators see a gray note in chat, because it is done with the command /attribute**

```
set [the] ((scale|body size)|jump (strength|power)|step height|attack damage|attack speed|movement speed|knockback resistance|reach|safe fall distance|follow range|gravity strength|base armo[u]r) [attribute] of %entities% to %number%
set %entities%'[s] ((scale|body size)|jump (strength|power)|step height|attack damage|attack speed|movement speed|knockback resistance|reach|safe fall distance|follow range|gravity strength|base armo[u]r) [attribute] to %number%
```

Example:

```skript
set scale of player to 0.5
```

**Back to what is normal for this mob or player**

```
reset [the] ((scale|body size)|jump (strength|power)|step height|attack damage|attack speed|movement speed|knockback resistance|reach|safe fall distance|follow range|gravity strength|base armo[u]r) [attribute] of %entities%
reset %entities%'[s] ((scale|body size)|jump (strength|power)|step height|attack damage|attack speed|movement speed|knockback resistance|reach|safe fall distance|follow range|gravity strength|base armo[u]r) [attribute]
```

Example:

```skript
reset scale of player
```

**Nothing can hurt them any more, except falling out of the world and /kill. It ends when a player leaves or the server stops**

```
make %entities% (invulnerable|invincible|(vulnerable|vincible))
(enable|disable) god mode (of|for) %entities%
```

Example:

```skript
make player invulnerable
```

**Without it a mob stands still like a statue, good for shops and decoration. It doesn't work for players**

```
(enable|disable) [the] (ai|artificial intelligence) of %entities%
(enable|disable) %entities%'[s] (ai|artificial intelligence)
```

Example:

```skript
disable ai of last spawned entity
```

**For everything about mobs that has no syntax of its own. The data is written as in the command /data; the Minecraft Wiki lists what each mob knows. It doesn't work for players**

```
(add|merge) nbt [data] %text% (to|into) %entities%
```

Example:

```skript
add nbt "{powered:1b}" to last spawned creeper
```

**Another colour for sheep, shulkers and the collars of dogs and cats. The game has 16 of them, the nearest one is used**

```
dye %entities% %color%
```

Example:

```skript
dye target entity pink
```

**Shows how someone hits, without hurting anybody**

```
(make|let|force) %entities% [to] swing [(the[ir]|his|her|its|main)] [off[-| ]]((arm|hand)[s])
```

Example:

```skript
make player swing arm
```

**All hearts and all food**

```
(fully (heal|restore)|restore) %players%
```

Example:

```skript
restore player
```

### Mobs and health: conditions

**Is a potion effect working on them?**

```
%entities% has [the] [potion] [effect[s]] [of] %potion effect types% [(effect|potion)] [active]
%entities% has [(the|a|an)] (potion|potion effect) [of] %potion effect types% [active]
```

Example:

```skript
if player has night vision:
	send "You can see in the dark"
```

**Is it on fire?**

```
%entities% is (burning|ignited|on fire)
```

Example:

```skript
if player is burning:
	extinguish player
```

**By a potion or a script. Whether a player is hidden from another asks `can see`**

```
%entities% is (invisible|visible)
```

Example:

```skript
if target entity is invisible:
	send "I can feel something here"
```

**Does it have a shining outline?**

```
%entities% is glowing
```

Example:

```skript
if target entity is glowing:
	send "Found it!"
```

**Was it told to make no sounds?**

```
%entities% is silent
```

Example:

```skript
if target entity is silent:
	unsilence target entity
```

**Does it fall? See `disable gravity`**

```
%entities% has gravity
```

Example:

```skript
if target entity doesn't have gravity:
	enable gravity of target entity
```

**Is an animal, a villager or a zombie young?**

```
%entities% is (a (baby|child)|an adult)
```

Example:

```skript
if target entity is a baby:
	send "How cute"
```

**Does an animal belong to someone?**

```
%entities% is (tamed|domesticated|untamed)
```

Example:

```skript
if target entity is tamed:
	send "Somebody's pet"
```

**Was a pet told to sit?**

```
%entities% is sitting
```

Example:

```skript
if target entity is sitting:
	send "Good dog"
```

**Is a player in a bed?**

```
%entities% is (sleeping|asleep)
```

Example:

```skript
if player is sleeping:
	send action bar "Good night"
```

**Does a player fly with an elytra?**

```
%entities% is gliding
```

Example:

```skript
if player is gliding:
	push player up with speed 1
```

**Does a player swim? Standing in water is `is in water`**

```
%entities% is swimming
```

Example:

```skript
if player is swimming:
	send action bar "Splash"
```

**Does it live?**

```
%entities% is (alive|dead)
```

Example:

```skript
if {boss} is alive:
	broadcast "The boss is still there"
```

**Is it still in the world?**

```
%entities% is [still] (valid|there)
```

Example:

```skript
if {boss} is valid:
	kill {boss}
```

**Does it stand on something?**

```
%entities% is on [the] ground
```

Example:

```skript
if player is on ground:
	push player up with speed 1
```

**Is it in water or lava?**

```
%entities% is (in|within|swimming in) (water|lava)
%entities% is wet
```

Example:

```skript
if player is in water:
	send "Splash"
```

**Does it sit on something?**

```
%entities% is riding [%entitytypes%]
```

Example:

```skript
if player is riding a pig:
	send "Oink"
```

**What does someone hold?**

```
%entities% is (holding|wielding) %items% [in [main] hand]
%entities% ha(s|ve) %items% in [main] hand
```

Example:

```skript
if player is holding a stick:
	send "Magic"
```

**What does someone wear?**

```
%entities% is wearing %items%
```

Example:

```skript
if player is wearing a diamond helmet:
	send "Safe"
```

**Is nothing between them?**

```
%entities% has [a] [direct] line of sight to %entities%
%entities% can see %entities%
```

Example:

```skript
if player has line of sight to target entity:
	send "There"
```

**Was it made invulnerable by a script?**

```
%entities% is (invulnerable|invincible|vulnerable)
%entities% has god mode
```

Example:

```skript
if player is invulnerable:
	send "Nothing can hurt you"
```

### Mobs and health: values

**The newest thing that a script made appear**

```
[the] [last[ly]] (spawned|summoned|shot|dropped|created) (entity|mob|item|projectile|hologram|%entitytype%)
```

Example:

```skript
spawn a pig at player
set {pet::%player%} to last spawned entity
```

**The most health something can have, in hearts** (can be changed)

```
[the] max[imum] health of %entities%
%entities%'[s] max[imum] health
```

Example:

```skript
set player's max health to 15
```

**How much health something has, in hearts. A player normally has 10** (can be changed)

```
[the] health of %entities%
%entities%'[s] health
```

Example:

```skript
set player's health to 10
```

**How strong a potion effect is; 0 without it**

```
[the] (level|tier) of [the] [potion] [effect] %potion effect type% (of|on) %entity%
[the] %potion effect type% (level|tier) of %entity%
```

Example:

```skript
send "%level of speed of player%"
```

**The potion effects someone has**

```
[(all [[of] the]|the)] [active] potion effects (of|on) %entities%
```

Example:

```skript
loop potion effects of player:
	send "%loop-value%"
```

**What someone rides on**

```
[the] vehicle[s] of %entities%
%entities%'[s] vehicle[s]
```

Example:

```skript
kill player's vehicle
```

**What someone wears**

```
[the] (helmet|chestplate|(leggings|legs)|boots) [slot] of %entities%
%entities%'[s] (helmet|chestplate|(leggings|legs)|boots) [slot]
```

Example:

```skript
set player's helmet to diamond helmet
```

**Everything someone wears**

```
[the] armo[u]r [contents|items] of %entities%
%entities%'[s] armo[u]r [contents|items]
```

Example:

```skript
clear player's armor
```

**What someone holds**

```
[the] ([held] (tool|item)|weapon|held item) of %entities%
%entities%'[s] ([held] (tool|item)|weapon|held item)
[the] off hand (tool|item) of %entities%
%entities%'[s] off hand (tool|item)
[the] (tool|held item|weapon) [of %entities%]
[the] item in %entities%'[s] [main] hand
```

Example:

```skript
if player's tool is a diamond sword:
	send "Nice sword"
```

**What kind of mob something is**

```
[the] type of %entities%
%entities%'[s] type
```

Example:

```skript
send "%type of target entity%"
```

**How long it has been there**

```
[the] (age|time lived|time alive) of %entities%
%entities%'[s] (age|time lived|time alive)
```

Example:

```skript
if age of event-entity > 5 minutes:
	delete event-entity
```

**All mobs of a kind in the loaded part of the worlds**

```
[all [[of] the]|the] %entitytypes% [(in|of) [world[s]] %worlds%]
[(all [[of] the]|the)] entities of type[s] %entitytypes% [(in|of) [world[s]] %worlds%]
```

Example:

```skript
kill all zombies in player's world
```

**All mobs or players near a place**

```
[all [[of] the]|the] %entitytypes% (within|[with]in radius) %number% [(block[s]|met(er|re)[s])] (around|of) %location%
[all [[of] the]|the] %entitytypes% (around|near) %location% in radius %number%
```

Example:

```skript
loop all players in radius 10 of player:
	send "Hi" to loop-value
```

**The mob or player that is closest, but not the one that asks**

```
[the] (nearest|closest) %entitytype% [[relative] to %entity/location%]
[the] %entitytype% (nearest|closest) to %entity/location%
```

Example:

```skript
send "%nearest player to player%"
```

**The mob or player that a player looks at, or that a mob attacks. For mobs it can be changed** (can be changed)

```
[the] target[ed] [%entitytype%] [entity] [of %entities%]
%entities%'[s] target[ed] [%entitytype%] [entity]
```

Example:

```skript
damage player's target by 1 heart
```

**One of the mobs of a kind by chance**

```
[a] random %entitytype% [out] of %entities%
```

Example:

```skript
kill random zombie of all mobs
```

**Whom a pet belongs to; it can be someone who is offline** (can be changed)

```
[the] (owner|tamer) of %entities%
%entities%'[s] (owner|tamer)
```

Example:

```skript
if owner of target entity is player:
	send "That's your dog"
```

## Moving and teleporting

### Moving and teleporting: things to do

**Moves someone to a place, player or world spawn**

```
[(make|let|force)] teleport[s] %entities% (to|%direction%) %location%
tp %entities% to %location%
```

Example:

```skript
teleport player to {home::%player%}
```

**Gives a push. Speed 1 is a small jump**

```
(push|thrust|launch|knock[back]) [the] %entities% [(along|in)] %direction% [(at|with) [a] (speed|velocity|force) [of] %number%]
(push|thrust|pull) %entities% (towards|away from) %location% [(at|with) [a] (speed|velocity|force) [of] %number%]
(push|thrust|launch) [the] %entities% in [the] direction of [the] %entity/location% [(at|with) [a] (speed|velocity|force) [of] %number%]
```

Example:

```skript
push player upwards with speed 1.5
```

**Turns someone towards a place**

```
(force|make) %entities% [to] (face [towards]|look [(at|towards)]) %location%
```

Example:

```skript
make player look at {spawn}
```

**Teleports to a safe place on the ground by chance, at most so far away. Several players go to different places**

```
randomly teleport %entities% within %number% (blocks|block|meters|metres) (of|around) %location%
```

Example:

```skript
randomly teleport player within 1000 blocks around spawn
```

### Moving and teleporting: values

**How fast and where something flies** (can be changed)

```
[the] velocit(y|ies) of %entities%
%entities%'[s] velocit(y|ies)
```

Example:

```skript
set velocity of player to vector(0, 2, 0)
```

**Where the eyes are**

```
[the] (head|eye[s]) [location[s]] of %entities%
%entities%'[s] (head|eye[s]) [location[s]]
```

Example:

```skript
set {_l} to eye location of player
```

**The item of a dropped item**

```
[the] item [inside] of %entities%
%entities%'[s] item [inside]
```

Example:

```skript
send "%item of event-entity%"
```

## Tags

### Tags: things to do

**Makes a group of your own. Its full name begins with `skript:`; it is gone when the server stops**

```
register [a[n]] [custom] (item|block|entity [type]) tag named %text% (containing|using) %entitytypes/items%
```

Example:

```skript
on load:
	register an item tag named "money" containing gold ingot and emerald
```

### Tags: conditions

**Is it in the group?**

```
%items/entities/entitytypes% is tagged (as|with) %minecrafttags/texts%
```

Example:

```skript
on right click:
	if block is tagged with "logs":
		send "Wood"
```

### Tags: values

**A group of items, blocks or mobs that the game or a script knows, such as `"logs"`, `"swords"` or `"skeletons"`**

```
[((minecraft|vanilla|datapack|paper)|(custom|skript))] [(item|block|entity [type])] tag[s] %texts%
```

Example:

```skript
if player's tool is tagged with item tag "swords":
	send "Careful with that"
```

**All groups something is in**

```
[(all [[of] the]|the)] [((minecraft|vanilla|datapack|paper)|(custom|skript))] [(item|block|entity [type])] tags of %item/entity/entitytype%
%item/entity/entitytype%'[s] [((minecraft|vanilla|datapack|paper)|(custom|skript))] [(item|block|entity [type])] tags
```

Example:

```skript
send "%tags of player's tool%"
```

**All groups there are**

```
[(all [[of] the]|the)] [((minecraft|vanilla|datapack|paper)|(custom|skript))] (item|block|entity [type]) tags
(all [[of] the]|the) [((minecraft|vanilla|datapack|paper)|(custom|skript))] tags
```

Example:

```skript
loop all block tags:
	send "%loop-value%"
```

**What is in a group**

```
[the] tag (contents|values) of %minecrafttag%
%minecrafttag%'[s] tag (contents|values)
```

Example:

```skript
give player random element out of tag contents of tag "swords"
```

**The full name of a tag, such as `minecraft:logs`**

```
[the] [namespace[d]] key[s] of %minecrafttags%
%minecrafttags%'[s] [namespace[d]] key[s]
```

Example:

```skript
send key of tag "logs"
```

## Inventories and menus

### Inventories and menus: things to do

**Makes a menu; the lines below fill it, there `event-inventory` is the menu. It opens at the end if players are named** (lines below it can change it)

```
(create|make) [a] [new] menu [(named|with name)] %text% with %number% row[s] [(for|to) %players%]
```

Example:

```skript
create a menu named "&8Warps" with 1 row:
	set slot 0 of event-inventory to compass named "&aSpawn"
	open event-inventory to player
```

**Opens a menu or a chest for players, from any distance. An ender chest opens only for its owner**

```
(open|show) %inventory% (to|for) %players%
(open|show) %players% %inventory%
```

Example:

```skript
open {_menu} to player
```

**Closes what a player looks at**

```
close [the] inventory [view] (to|of|for) %players%
close %players%'[s] inventory [view]
close [the] inventory [view]
```

Example:

```skript
close player's inventory
```

**Lets items lie on the ground**

```
drop %items% [%direction% %locations%] [without velocity]
```

Example:

```skript
drop 3 diamonds at player
```

**Puts the same item into many slots at once: those that are empty, those around the edge, or all**

```
fill [the] (empty|free) slots (of|in) %inventories% with %item%
fill [the] (rest|border) of %inventories% with %item%
fill %inventories% with %item%
```

Example:

```skript
fill the border of {_menu} with gray stained glass pane named " "
```

**Sorts the items by their kind and puts those together that stack. A player's hotbar, armour and off hand stay as they are**

```
tidy [up] %inventories/players%
```

Example:

```skript
tidy up player's inventory
```

**Moves everything that fits; the rest stays where it is**

```
(move|transfer) [all] [the] items (from|of|in) %inventory/player% [in]to %inventory/player%
```

Example:

```skript
move all items from player's inventory to player's ender chest
```

**Changes all items of a kind, each stack keeps its size**

```
replace [all] [the] %items% (in|of) %inventory/player% with %item%
```

Example:

```skript
replace all dirt in player's inventory with diamond
```

**Keeps everything a player carries in a list variable, with armour and off hand, to bring it back later**

```
(save|remember) [the] inventory of %player% (as|in) %objects%
(save|remember) %player%'[s] inventory (as|in) %objects%
```

Example:

```skript
save player's inventory in {inventories::%player%::*}
```

**Gives back what was saved with `save inventory`. What the player carries now is lost**

```
(restore|load) [the] inventory of %player% from %objects%
(restore|load) %player%'[s] inventory from %objects%
```

Example:

```skript
restore player's inventory from {inventories::%player%::*}
```

### Inventories and menus: conditions

**Is there room?**

```
%inventory/player% (can hold|has [enough] (space|room) (for|to hold)) %items%
%inventory/player% (can't|cannot|can not) hold %items%
```

Example:

```skript
if player's inventory has space for 5 diamonds:
	give player 5 diamonds
```

**Is there no empty slot left? Armour and the off hand don't count**

```
%inventories/players% is full
```

Example:

```skript
if player's inventory is full:
	send "&cNo room!"
```

### Inventories and menus: values

**How many of an item someone has**

```
[the] (amount|number|count) of %items% (in|of) %inventory/player%
```

Example:

```skript
if amount of diamonds in player's inventory >= 10:
	send "Rich"
```

**What is in the ender chest of a player**

```
[the] ender chest[s] [inventory] of %players%
%players%'[s] ender chest[s] [inventory]
```

Example:

```skript
add 5 diamonds to player's ender chest
```

**A new menu with 1 to 6 rows of 9 slots. Players can't take its items; use `on inventory click`**

```
[a] [new] chest inventory (named|with name) %text% [with %number% row[s]]
[a] [new] chest inventory with %number% row[s] [(named|with name) %text%]
[a] [new] chest inventory
[a] [virtual] chest [inventory] (with size %number%|with %number% rows) (named|with name) %text%
```

Example:

```skript
set {_menu} to chest inventory named "&8Shop" with 3 rows
set slot 13 of {_menu} to diamond named "&bBuy"
open {_menu} to player
```

**The newest menu**

```
[the] last (created|made) menu
```

Example:

```skript
open last created menu to player
```

**Slots by number. Menus count from 0 at the top left; for players 0 to 8 is the hotbar, 36 to 39 the armour, 40 the off hand**

```
[the] slot[s] %numbers% of %inventory/player%
%inventory/player%'[s] slot[s] %numbers%
```

Example:

```skript
set slot 4 of {_menu} to barrier named "&cClose"
```

**The first free place**

```
[the] first empty slot (of|in) %inventory/player%
%inventory/player%'[s] first empty slot
```

Example:

```skript
set first empty slot of {_menu} to stone
```

**The menu or chest a player looks at**

```
[the] (current|open|top) inventory [of %players%]
%players%'[s] (current|open|top) inventory
```

Example:

```skript
if player's current inventory is {-shop}:
	close player's inventory
```

**The slots that have some kind of item**

```
[all [[of] the]] %itemtypes% ([with]in|contained in) [[the] inventor(y|ies)] %inventories%
```

Example:

```skript
loop all diamonds in player's inventory:
	set loop-slot to dirt
```

**Every filled slot**

```
[all [[of] the]] items ([with]in|of|contained in) [[the] inventor(y|ies)] %inventories%
```

Example:

```skript
loop items in player's inventory:
	send "%loop-value%"
```

**How many rows a menu has**

```
[the] number of rows of %inventory%
[the] (amount of rows|rows|row count) of %inventory%
```

Example:

```skript
send rows of {_menu}
```

**Who looks at a menu**

```
[the] viewers of %inventory%
%inventory%'[s] viewers
```

Example:

```skript
loop viewers of {-shop}:
	send "Sale!" to loop-value
```

**What a player carries, or what is in a chest, barrel, furnace, hopper and so on, in a minecart or boat with a chest, or on a donkey or llama with one**

```
[the] inventor(y|ies) of %entities/blocks%
%entities/blocks%'[s] inventor(y|ies)
```

Example:

```skript
on right click on chest:
	add diamond to inventory of event-block
```

**The slots around the edge of a menu, or all that have no item**

```
[(all [[of] the]|the)] (border|(empty|free)) slots (of|in) %inventory/player%
```

Example:

```skript
set border slots of {_menu} to black stained glass pane named " "
```

**One row or column of a menu. The first is 1**

```
[(all [[of] the]|the)] slots (of|in) (row|column) %number% (of|in) %inventory/player%
```

Example:

```skript
set slots of row 3 of {_menu} to lime stained glass pane
```

## Blocks

### Blocks: things to do

**Fills a box quickly, also a big one**

```
set [all] [the] blocks (within|(from|between)) %location% (to|and) %location% to %item%
```

Example:

```skript
set all blocks between {a} and {b} to stone
```

**Changes only some blocks in a box**

```
replace [all] [the] %items% (within|(from|between)) %location% (to|and) %location% with %item%
```

Example:

```skript
replace all stone between {a} and {b} with gold ore
```

**Breaks blocks, they drop their items**

```
break %blocks% [naturally] [using %item%]
```

Example:

```skript
break player's target block
```

**Copies a part of the world with chests and signs, at most 32768 blocks. The last place is the corner with the lowest numbers. Good to bring an arena back after a game**

```
clone [all] [the] blocks (between|within|from) %location% (and|to) %location% to %location%
```

Example:

```skript
clone the blocks between {arena copy::1} and {arena copy::2} to {arena}
```

**Changes the biome of a box: colours of grass and water, weather and mobs**

```
set [the] biome (between|within|from) %location% (and|to) %location% to %biome%
```

Example:

```skript
set the biome between {a} and {b} to desert
```

**Makes a tree of the game grow, such as oak, birch, spruce, jungle, acacia, dark oak or cherry, or places any other feature or structure by its name**

```
(grow|plant|generate) [a[n]] <.+> tree (at|on) %locations%
(place|generate) [the] (feature|structure) %text% (at|on) %locations%
```

Example:

```skript
grow a cherry tree at player
```

### Blocks: conditions

**Can one stand on it?**

```
%blocks% is [a] solid [block]
```

Example:

```skript
if block below player is solid:
	send "Safe"
```

### Blocks: values

**All blocks up to the sky or down to the bottom of the world**

```
[(all [[of] the]|the)] blocks (above|(below|under)) %location%
```

Example:

```skript
loop blocks above player:
	if loop-block is not air:
		send "There is a roof"
		stop loop
```

**The block at a place or next to it**

```
[the] block[s] (at|of|in) %locations%
[the] block[s] %direction% %locations%
%locations%'[s] block
```

Example:

```skript
set block below player to gold block
```

**The block someone looks at, up to 100 blocks away**

```
[the] [actual[ly]|exact] target[ed] block[s] [of %players%]
%players%'[s] [actual[ly]|exact] target[ed] block[s]
```

Example:

```skript
set player's target block to glass
```

**All blocks in a ball**

```
[(all [[of] the]|the)] blocks (in|within) radius %number% [(of|around) %location%]
[(all [[of] the]|the)] blocks around %location% in radius %number%
[(all [[of] the]|the)] blocks within %number% (block|met(er|re))[s] (of|around) %location%
```

Example:

```skript
loop blocks in radius 3 around player:
	if loop-block is dirt:
		set loop-block to grass block
```

**All blocks in a box with these corners**

```
[(all [[of] the]|the)] blocks (within|(from|between)) %location% (to|and) %location%
```

Example:

```skript
set blocks between {a} and {b} to air
```

**A row of blocks in a direction**

```
[(all [[of] the]|the)] blocks %direction% %location% (to|until) %number%
```

Example:

```skript
loop blocks above player until 5:
	set loop-block to ladder
```

**The kind of a block with all details**

```
[the] block (data|state) of %blocks%
%blocks%'[s] block (data|state)
```

Example:

```skript
set {_b} to block data of target block
```

**One detail of a block, such as `facing` or `open`**

```
[the] block (state|property) %text% of %blocks%
```

Example:

```skript
if block property "open" of target block is "true":
	send "It is open"
```

**How bright it is, from 0 to 15**

```
[the] light level [(of|at) %location%]
```

Example:

```skript
if light level at player < 8:
	send "Dark here"
```

**The biome at a place**

```
[the] biome (of|at) %locations%
%locations%'[s] biome
```

Example:

```skript
send "You are in a %biome of player%"
```

**The top block at a place**

```
[the] highest [solid] block (at|of) %locations%
%locations%'[s] highest [solid] block
```

Example:

```skript
teleport player to location above highest block at player
```

**The six blocks at the sides of a block, above and below it**

```
[(all [[of] the]|the)] blocks (next to|touching) %blocks%
```

Example:

```skript
loop blocks next to event-block:
	if loop-block is lava:
		send "&cCareful, lava!"
```

**The block and all of the same kind that touch it, one after another: a whole vein of ore or the trunk of a tree. At most 100 if you don't say how many**

```
[(all [[of] the]|the)] blocks (connected|attached) to %block% [up to %number%]
```

Example:

```skript
on break of any ore:
	break blocks connected to event-block using player's tool
```

**Parts of a box with two corners: its four walls, floor, roof, the frame of its edges, or everything around it**

```
[(all [[of] the]|the)] (wall[s]|floor|(roof|ceiling)|(frame|edges)|shell) blocks (between|from) %location% (and|to) %location%
```

Example:

```skript
set wall blocks between {a} and {b} to glass
```

## Signs

### Signs: things to do

**Lets the text of signs shine, or not**

```
make [[the] (front|back) [side[s]] of] %blocks% have (glowing|(normal|non[-| ]glowing)) text
```

Example:

```skript
make target block have glowing text
```

**Nobody can write on a waxed sign**

```
(wax|unwax) %blocks%
```

Example:

```skript
wax target block
```

### Signs: conditions

**Does the text of a sign shine?**

```
[[the] (front|back) [side[s]] of] %blocks% has glowing text
```

Example:

```skript
if target block has glowing text:
	send "Bright"
```

### Signs: values

**One line of a sign, 1 to 4. In `on sign change` it is what someone just wrote** (can be changed)

```
[the] line %number% [of [the] (front|back) [side]] [of %block%]
[the] ((1st|first)|(2nd|second)|(3rd|third)|(4th|fourth)) line [of [the] (front|back) [side]] [of %block%]
```

Example:

```skript
on right click on oak sign:
	if line 1 of event-block is "[Heal]":
		heal player
		set line 2 of event-block to "&2%player%"
```

**All four lines of a sign** (can be changed)

```
[(all [[of] the]|the)] lines [of [the] (front|back) [side]] [of %block%]
```

Example:

```skript
on right click on oak sign:
	loop lines of event-block:
		send "%loop-value%"
```

**The dye of the text of a sign** (can be changed)

```
[the] sign [text] colo[u]r of %blocks%
%blocks%'[s] sign [text] colo[u]r
```

Example:

```skript
set sign color of target block to blue
```

## Worlds, time and weather

### Worlds, time and weather: things to do

**Changes the time of day**

```
set [the] time (in|of) %worlds% to (day|noon|night|midnight)
make it (day|noon|night|midnight) [in %worlds%]
```

Example:

```skript
make it day
```

**Changes the weather**

```
make it ((sunny|clear)|(rain|rainy)|(thunder|stormy)) [in %worlds%]
```

Example:

```skript
make it rain
```

**Changes how hard the game is, in all worlds**

```
set [the] difficult(y|ies) (of|in) %worlds% to (peaceful|easy|normal|hard)
set %worlds%'[s] difficult(y|ies) to (peaceful|easy|normal|hard)
```

Example:

```skript
set difficulty of world "world" to hard
```

**Changes a rule of the game**

```
set [the] gamerule %text% (of|in) %worlds% to %number/boolean/text%
set [the] gamerule %text% to %number/boolean/text%
set [the] gamerule <.+> (of|in) %worlds% to %number/boolean/text%
set [the] gamerule <.+> to %number/boolean/text%
```

Example:

```skript
set gamerule "keep_inventory" to true
```

**Writes the worlds to the disk**

```
save [[the] world[s]] [%worlds%]
```

Example:

```skript
save worlds
```

**The same as the command /skript**

```
(reload|(enable|load)|(disable|unload)) [the] s(k|c)ript[s] [file[s]] [named] %texts%
```

Example:

```skript
reload script "shop"
```

**Stops the server**

```
(stop|shut down) [the] server
```

Example:

```skript
stop the server
```

**How many blocks the world border is wide, at once or slowly. It is the border of the player's world if you don't name one**

```
set [the] (size|width) of [the] world border [(of|in) %world%] to %number% [(over|in|within) %timespan%]
set [the] world border [(size|width)] [(of|in) %world%] to %number% [(over|in|within) %timespan%]
```

Example:

```skript
set size of world border to 100 over 5 minutes
```

**Makes the world border wider or narrower than it is now**

```
(grow|widen|shrink) [the] world border [(of|in) %world%] by %number% [block[s]] [(over|in|within) %timespan%]
```

Example:

```skript
shrink world border by 50 blocks over 1 minute
```

**Where the middle of the world border is**

```
(center|centre|move) [the] world border (at|to|on) %location%
```

Example:

```skript
center world border at player
```

**As far away as it is in a new world**

```
(remove|reset) [the] world border [(of|in) %world%]
```

Example:

```skript
reset world border
```

**Everything stands still, only players can move. Scripts go on, too**

```
(freeze|unfreeze) [the] (game|world|server)
```

Example:

```skript
freeze the game
```

**How fast the game runs: 20 is normal, 10 half as fast, 40 twice. Waiting times in scripts change with it**

```
set [the] [game] tick rate to %number%
reset [the] [game] tick rate
```

Example:

```skript
set tick rate to 10
```

**The place goes on working while nobody is there, for farms and machines**

```
keep [the] chunk[s] (of|at) %locations% loaded
stop keeping [the] chunk[s] (of|at) %locations% loaded
```

Example:

```skript
keep the chunk at player loaded
```

### Worlds, time and weather: conditions

**Is it day or night?**

```
(it|%worlds%) is [currently] (day|night)[time]
[the] time is (day|night)
```

Example:

```skript
if it is night:
	send "Good night"
```

**How is the weather?**

```
it is (raining|thundering)
```

Example:

```skript
if it is raining:
	send "Take an umbrella"
```

**Is a script on?**

```
[the] script[s] [%texts%] is loaded
```

Example:

```skript
if script "shop" is loaded:
	send "Type /shop"
```

### Worlds, time and weather: values

**A world by its name: world, world_nether or world_the_end**

```
[the] world [(named|with name)] %text%
```

Example:

```skript
teleport player to spawn of world "world"
```

**The world someone is in**

```
[the] world[s] of %locations/entities%
%locations/entities%'[s] world[s]
```

Example:

```skript
if player's world is world "world_nether":
	send "Hot"
```

**All worlds**

```
[(all [[of] the]|the)] worlds
```

Example:

```skript
loop all worlds:
	send "%loop-world%"
```

**Where new players start. It can be set, only in the world `world`** (can be changed)

```
[the] spawn[s] [(point|location)[s]] [of %worlds%]
%worlds%'[s] spawn[s] [(point|location)[s]]
```

Example:

```skript
teleport player to spawn
```

**The time of day in the game** (can be changed)

```
[the] time[s] [([with]in|of) %worlds/entities%]
%worlds/entities%'[s] time[s]
```

Example:

```skript
set time in world "world" to 7:00
```

**Clear, rain or thunder** (can be changed)

```
[the] weather [(in|of) %worlds/entities%]
%worlds/entities%'[s] weather
```

Example:

```skript
set weather to rain
```

**What kind of world it is: normal, nether or the end**

```
[the] (environment|dimension) of %worlds%
%worlds%'[s] (environment|dimension)
```

Example:

```skript
if environment of player's world is nether:
	send "Hot"
```

**How high the water stands**

```
[the] sea level (of|in) %worlds%
%worlds%'[s] sea level
```

Example:

```skript
send sea level in player's world
```

**The names of all scripts that are on**

```
[(all [[of] the]|the)] [(loaded|enabled)] scripts
```

Example:

```skript
send "%scripts%"
```

**How many ticks the server makes in a second; 20 is good**

```
[the] (tps|ticks per second)
```

Example:

```skript
send "TPS: %tps%"
```

**How many milliseconds of work a tick needs, on average over the last 10 seconds. Up to 50 the server makes 20 ticks per second**

```
[the] [server] (mspt|(milliseconds|ms) per tick)
```

Example:

```skript
send "MSPT: %mspt%"
```

**How many megabytes of memory the server uses, with all plugins**

```
[the] [server] [used] (ram|memory) [usage]
```

Example:

```skript
send "RAM: %ram% MB"
```

**How many megabytes of memory of the computer are free**

```
[the] [server] free (ram|memory)
```

Example:

```skript
send "%free ram% MB are free"
```

**How many megabytes of memory the computer has. Gourd has no limit of its own, other than servers in Java**

```
[the] [server] (total|max[imum]) (ram|memory)
```

Example:

```skript
send "%ram% of %total ram% MB"
```

**The version of the game**

```
[the] minecraft version
```

Example:

```skript
send minecraft version
```

**The version of this plugin**

```
[the] skript version
```

Example:

```skript
send skript version
```

**The name of this file**

```
[the] [current] script['s] [name]
```

Example:

```skript
send script name
```

## Explosions, lightning and particles

### Explosions, lightning and particles: things to do

**Lets lightning strike. With `effect` it hurts nobody**

```
(strike|create) lightning effect [%direction% %locations%]
(strike|create) lightning [%direction% %locations%]
```

Example:

```skript
strike lightning at target block
```

**Makes something explode. A safe explosion only looks and hurts nobody; 4 is like TNT**

```
[(create|make)] [a[n]] [safe] explosion (of|with) (force|strength|power) %number% [%direction% %locations%] [with fire]
[(create|make)] [a] fake explosion [effect] [%number%] [%direction% %locations%]
```

Example:

```skript
create a safe explosion with force 4 at player
```

**A firework that explodes at once, as a ball, large ball, star, creeper or burst**

```
(launch|spawn|create) [a] firework [[with] colo[u]r[ed] %colors%] [%direction% %locations%]
(launch|spawn|create) [a] [%colors%] firework [%direction% %locations%]
(launch|spawn|create) [a] (star|creeper|(large|big) ball|burst)[ shaped] firework [[with] colo[u]r[ed] %colors%] [%direction% %locations%]
```

Example:

```skript
launch firework coloured red and blue above player
```

**Shows particles, to everyone near or only to some players**

```
(play|show|draw|spawn) %number% [of] %particles% [particle[s]] [%direction% %locations%] [(to|for) %players%]
(play|show|draw|spawn) %particles% [particle[s]] [%direction% %locations%] [(to|for) %players%]
(play|show|draw|spawn) %number% [of] %particles% [particle[s]] [%direction% %locations%] (offset by|with offset) %vector% [(at|with) speed %number%]
```

Example:

```skript
draw 20 heart particles above player
```

**Shows coloured dust**

```
(play|show|draw|spawn) [%number% [of]] %color% dust [particle[s]] [%direction% %locations%]
```

Example:

```skript
draw 10 of red dust at player
```

## Vectors

### Vectors: things to do

**Pushes along a vector**

```
push %entities% (in direction|along) %vector% [(at|with) (speed|force) %number%]
```

Example:

```skript
push player along vector(0, 1, 0) with speed 2
```

**Turns vectors in variables**

```
rotate %vectors% around %vector% by %number% [degrees]
```

Example:

```skript
rotate {_v} around vector(0, 1, 0) by 45
```

### Vectors: values

**Three numbers for a direction with a length**

```
[a] [new] vector [(from|at|to)] %number%, %number%(, | and )%number%
```

Example:

```skript
set {_v} to vector 0, 1, 0
```

**The way from one place to another**

```
[the] vector (from|between) %location% (to|and) %location%
```

Example:

```skript
set {_v} to vector from player to {target}
```

**A direction of length 1**

```
[a] [new] vector (from|with) yaw %number% and pitch %number%
```

Example:

```skript
set {_v} to vector from yaw 90 and pitch 0
```

**A place as a vector, or where someone looks**

```
[the] vector of %locations%
[the] (look|view) direction of %locations%
```

Example:

```skript
push player in direction look direction of player with speed 2
```

**The same direction with length 1**

```
normali(z|s)ed %vectors%
%vectors% normali(z|s)ed
```

Example:

```skript
set {_v} to normalized {_v}
```

**How long a vector is**

```
[the] (vector|standard) length[s] of %vectors%
%vectors%'[s] (vector|standard) length[s]
```

Example:

```skript
send vector length of {_v}
```

**Dot product**

```
%vector% dot %vector%
```

Example:

```skript
set {_d} to {_a} dot {_b}
```

**Cross product**

```
%vector% cross %vector%
```

Example:

```skript
set {_c} to {_a} cross {_b}
```

**The angle in degrees**

```
[the] angle between %vector% and %vector%
```

Example:

```skript
send angle between {_a} and {_b}
```

**One number of a vector. It can be changed if the vector is in a variable** (can be changed)

```
[the] (x|y|z) [component] of %vectors%
%vectors%'[s] (x|y|z) [component]
```

Example:

```skript
set {_v} to vector(1, 2, 3)
set y of {_v} to 5
```

**The length multiplied with itself**

```
[the] squared length[s] of %vectors%
%vectors%'[s] squared length[s]
```

Example:

```skript
send squared length of {_v}
```

**A vector from a distance and one or two angles**

```
[a] [new] (cylindrical|spherical) vector [(from|with)] [radius] %number%, [yaw] %number%(,[ and]| and) [(height|pitch)] %number%
```

Example:

```skript
loop integers from 0 to 35:
	set {_v} to cylindrical vector radius 2, yaw loop-value * 10, height 1
```

**The part of a vector that goes the way of another**

```
[the] vect[or] projection [of] %vector% on[to] %vector%
```

Example:

```skript
set {_p} to vector projection of {_a} onto {_b}
```

**The place that a vector means**

```
%vector% to location in %world% [with yaw %number% and pitch %number%]
location (from|of) %vector% in %world% [with yaw %number% and pitch %number%]
```

Example:

```skript
teleport player to location of {_v} in player's world
```

**A vector turned around another**

```
%vectors% rotated around %vector% by %number% [degrees]
```

Example:

```skript
set {_v} to {_v} rotated around vector(1, 1, 1) by 45
```

**A direction by chance**

```
[a] random vector
```

Example:

```skript
push player along random vector
```

**A turned vector**

```
%vectors% rotated around [the] (x|y|z) axis by %number% [degrees]
```

Example:

```skript
set {_v} to {_v} rotated around y-axis by 90
```

## Cooldowns

### Cooldowns: things to do

**Remembers that a player has to wait. You choose the name; each player has a time of their own for it. It goes on when the server restarts, because it is kept in {cooldown::name::uuid}**

```
start [a|the] cooldown %text% (of|with) %timespan% for %players%
put %players% on cooldown [for] %text% for %timespan%
```

Example:

```skript
start cooldown "kit" of 5 minutes for player
```

**The player doesn't have to wait any longer**

```
end [the] cooldown %text% (of|for) %players%
```

Example:

```skript
end cooldown "kit" of player
```

### Cooldowns: conditions

**Does a player still have to wait?**

```
%players% is on cooldown [for] %text%
%players% has [a] cooldown %text%
```

Example:

```skript
if player is on cooldown "kit":
	send "&cWait %cooldown "kit" of player%"
	stop
```

### Cooldowns: values

**How long a player still has to wait. It can be changed** (can be changed)

```
[the] [remaining] cooldown %text% (of|for) %players%
```

Example:

```skript
remove 10 seconds from cooldown "kit" of player
```

## Shapes

### Shapes: things to do

**Shapes made of particles, or of dust in a colour. Everyone near sees them, or only the players you name**

```
(draw|show|play) [a] (circle|(sphere|ball)) of %particles/colors% [(particle|dust)[s]] around %location% with radius %number% [(for|to) %players%]
(draw|show|play) [a] (spiral|helix) of %particles/colors% [(particle|dust)[s]] around %location% with radius %number% and height %number% [(for|to) %players%]
```

Example:

```skript
draw a circle of flame particles around player with radius 2
```

**A line of particles, such as the beam of a wand, or the edges of a box, to show someone where an area is**

```
(draw|show|play) [a] (line|box) of %particles/colors% [(particle|dust)[s]] (from|between) %location% (to|and) %location% [(for|to) %players%]
```

Example:

```skript
draw a line of red dust from player's head to player's target point
```

### Shapes: values

**Places all around another one. Without a number there are enough for particles to look like a line**

```
[(all [[of] the]|the)] points (of|on) [a] (circle|(sphere|ball)) around %location% with radius %number% [(and|with) %number% points]
```

Example:

```skript
loop points on a circle around player with radius 5 and 8 points:
	spawn a zombie at loop-value
```

**Places on the way from one to another, or on the edges of a box with these corners. A line has four of them in a block if you say nothing else**

```
[(all [[of] the]|the)] points (of|on) [a] (line|box) (between|from) %location% (and|to) %location% [every %number% block[s]]
```

Example:

```skript
loop points on a line from player to {home} every 2 blocks:
	draw 1 flame particle at loop-value
```

**Places that go around and up, from the bottom to the top**

```
[(all [[of] the]|the)] points (of|on) [a] (spiral|helix) around %location% with radius %number% and height %number% [(and|with) %number% turns]
```

Example:

```skript
loop points on a spiral around player with radius 1 and height 3:
	draw 1 flame particle at loop-value
	wait 1 tick
```

## Time and dates

### Time and dates: conditions

**Was it long ago?**

```
%date% (was|were) more than %timespan% [ago]
%date% (was|were) (at least|less than) %timespan% [ago]
```

Example:

```skript
if {last seen::%player%} was more than 1 day ago:
	send "Welcome back"
```

**Is a date over?**

```
%dates% is in the (past|future)
%dates% has passed
```

Example:

```skript
if {event} is in the past:
	send "It is over"
```

**On which day is a date? A day begins at midnight**

```
%dates% is (today|yesterday|tomorrow)
```

Example:

```skript
if {last reward::%player%} is today:
	send "Come back tomorrow"
```

**Is it Saturday or Sunday?**

```
%dates% is (on|at) [a|the] weekend
```

Example:

```skript
if now is on the weekend:
	broadcast "Double coins!"
```

**Are two dates on the same day?**

```
%date% is on the same day as %date%
```

Example:

```skript
if now is on the same day as {birthday}:
	broadcast "Happy birthday!"
```

### Time and dates: values

**The real date and time**

```
now
[the] current (date|time)
```

Example:

```skript
set {last seen::%player%} to now
```

**A date in the past**

```
%timespan% (ago|in the past|before [the] [date] %date%)
```

Example:

```skript
set {_yesterday} to 1 day ago
```

**A date in the future**

```
%timespan% (later|from now|in the future|(from|after) [the] [date] %date%)
```

Example:

```skript
set {_tomorrow} to 1 day from now
```

**How long something is ago**

```
[the] time since %dates%
```

Example:

```skript
send "Last seen %time since {last seen::%player%}% ago"
```

**How long it takes until then**

```
[the] (time [remaining]|remaining time) until %dates%
```

Example:

```skript
send "%time until {event}% left"
```

**A date as text. y year, M month, d day, H hour, m minute, s second**

```
%dates% formatted [human-readable] [(with|as) %text%]
[human-readable] formatted %dates% [(with|as) %text%]
```

Example:

```skript
send now formatted as "dd.MM.yyyy HH:mm"
```

**Seconds since 1970**

```
[the] (unix timestamp|unix time) of %dates%
%dates%'[s] unix (timestamp|time)
```

Example:

```skript
set {_t} to unix timestamp of now
```

**A date from the seconds since 1970**

```
[the] unix date of %numbers%
```

Example:

```skript
set {_d} to unix date of 1700000000
```

**A time as a number**

```
[the] (ticks|seconds|minutes|hours|days|weeks|months|years) (of|in) %timespans%
%timespans%'[s] (ticks|seconds|minutes|hours|days|weeks|months|years)
```

Example:

```skript
set {_s} to seconds of {_time}
```

**A time made from a number**

```
%number% (tick|second|minute|hour|day|week)[s]
```

Example:

```skript
wait {_n} seconds
```

**One part of a date as a number. The week begins with Monday, which is 1**

```
[the] (year|month|day of [the] week|day of [the] year|hour|minute|second|day [of [the] month]) of [the] [date] %dates%
```

Example:

```skript
if hour of now is between 8 and 12:
	send "Good morning"
```

**The name of the day of the week or of the month**

```
[the] (month|(weekday|day)) name of %dates%
```

Example:

```skript
send "Have a nice %day name of now%!"
```

**The first moment of a day, week, month, year or hour, of now or of another date. The week begins with Monday**

```
[the] (start|beginning) of [the] (day|week|month|year|hour) [of %date%]
```

Example:

```skript
if {last reward::%player%} < start of the day:
	send "&aA new reward waits for you!"
```

**A time as a clock shows it, such as 1:05 or 1:02:09. The stopwatch adds hundredths: 1:05.32**

```
%timespans% as [a] (clock|(stopwatch|race time))
```

Example:

```skript
send action bar "%time since {start::%player%} as clock%"
```

## Places and directions

### Places and directions: conditions

**Is a place inside a box with these corners?**

```
%locations% is within %location% and %location%
%locations% is between %location% and %location%
```

Example:

```skript
if player is within {arena::1} and {arena::2}:
	send "In the arena"
```

**Is someone in one of these worlds?**

```
%locations/entities% is (in|within|inside [of]) %worlds%
```

Example:

```skript
if player is in world "world_nether":
	send "Hot here"
```

**Is it near?**

```
%locations% is within %number% (block|metre|meter)[s] (around|of) %locations%
%locations% is (within|in) radius %number% (around|of) %locations%
```

Example:

```skript
if player is within 5 blocks of {spawn}:
	send "At spawn"
```

**Are two places in the same square of 16 by 16 blocks?**

```
%location% is in the same chunk as %location%
```

Example:

```skript
if player is in the same chunk as {shop}:
	send "Welcome to the shop"
```

### Places and directions: values

**Where something is, from a place or from where someone looks**

```
[%number% [(block|met(er|re))[s]] [to the]] ((north[ ]east)|(north[ ]west)|(south[ ]east)|(south[ ]west)|north|south|east|west)[ward[s]|ern|erly] [of]
[%number% [(block|met(er|re))[s]]] ((above|over|up[ward[s]])|(below|under[neath]|beneath|down[ward[s]]))
[%number% [(block|met(er|re))[s]]] [horizontal[ly]] ((in front [of]|forward[s])|(behind|backward[s])|([to the] left [of])|([to the] right [of]))
(at|in|on|to)
```

Example:

```skript
set block 2 blocks above player to stone
```

**Where someone or something is**

```
[the] (location|position) of %objects%
%objects%'[s] (location|position)
```

Example:

```skript
set {home::%player%} to location of player
```

**A place next to another**

```
[the] (location|position) %direction% %location%
```

Example:

```skript
teleport player to location 5 above player
```

**A place by its numbers**

```
[the] (location|position) [at] [(][x [= ]]%number%, [y [= ]]%number%, [and] [z [= ]]%number%[)] [[(in|of) [[the] world]] %world/text%]
```

Example:

```skript
teleport player to location at 0, 100, 0 in world "world"
```

**A place moved by a vector**

```
%locations% offset by %vectors%
%location% ~ %vectors%
```

Example:

```skript
set {_l} to player's location offset by vector(0, 5, 0)
```

**How many blocks are between two places**

```
[the] distance between %location% and %location%
[the] distance from %location% to %location%
```

Example:

```skript
if distance between player and {spawn} < 50:
	cancel event
```

**One of the numbers of a place** (can be changed)

```
[the] (x|y|z)[ ](coord[inate]|pos[ition]|loc[ation])[s] of %locations%
%locations%'[s] (x|y|z)[ ](coord[inate]|pos[ition]|loc[ation])[s]
```

Example:

```skript
send "You are at height %player's y-coordinate%"
```

**Where someone looks: yaw left and right, pitch up and down** (can be changed)

```
[the] (yaw|pitch) of %locations%
%locations%'[s] (yaw|pitch)
```

Example:

```skript
set {_yaw} to player's yaw
```

**The middle of the block a place is in**

```
[the] (middle|center) [point] of %locations%
%locations%'[s] (middle|center)
```

Example:

```skript
teleport player to center of {_block}
```

**The place in the middle of two others**

```
[the] midpoint (of|between) %location% and %location%
```

Example:

```skript
set {_m} to midpoint between {a} and {b}
```

**The same place, looking somewhere else**

```
%locations% with yaw %number% [and pitch %number%]
%locations% with pitch %number%
```

Example:

```skript
teleport player to player's location with yaw 0 and pitch 0
```

**How high a place is**

```
[the] (altitude|height) of %locations%
%locations%'[s] (altitude|height)
```

Example:

```skript
send player's altitude
```

**The direction someone looks: north, east, south or west**

```
[the] [horizontal] facing of %entities%
%entities%'[s] [horizontal] facing
```

Example:

```skript
send player's facing
```

**What a block would drop, with a tool or the bare hand**

```
[(all [[of] the]|the)] drops of %blocks% [(using|with) %item%]
%blocks%'[s] drops [(using|with) %item%]
```

Example:

```skript
give player drops of target block using diamond pickaxe
```

**A place by chance on the same height, at most so far away**

```
[a] random (location|point|place) within %number% (block|meter|metre)[s] (of|around) %location%
```

Example:

```skript
spawn a zombie at random location within 10 blocks of player
```

**A name for the chunk, 16 by 16 blocks, that something is in: world and numbers, such as `world 3 -2`. Good as an index for land that belongs to someone**

```
[the] chunk (id|key|name) of %locations%
%locations%'[s] chunk (id|key|name)
```

Example:

```skript
set {land::%chunk id of player%} to player
```

## Comparing

### Comparing: conditions

**Does it have a value?**

```
%objects% (exist[s]|(is|are) set)
%objects% (do[es](n't| not) exist|(is|are)(n't| not) set)
```

Example:

```skript
if {home::%player%} is set:
	teleport player to {home::%player%}
```

**Is nothing in it? For lists, texts, inventories and slots**

```
%objects% is empty
```

Example:

```skript
if player's tool is empty:
	send "Your hand is empty"
```

**Is something in a list, a text or an inventory?**

```
%objects% ((contain|have|include)[s]|has) %objects%
%objects% (doesn't|does not|don't|do not) (contain|have|include) %objects%
```

Example:

```skript
if {members::*} contains player:
	send "You are a member"
```

**Where the damage came from**

```
[the] damage (was|is|(wasn't|was not|isn't|is not)) (caused by|done by) %damage causes%
```

Example:

```skript
on damage:
	if damage was caused by fall:
		cancel event
```

**What kind of value is it?**

```
%objects% is (a|an) (number|text|string|player|item|block|location|entity|boolean)
```

Example:

```skript
if {_x} is a number:
	add 1 to {_x}
```

**Is a number, date or time in a range?**

```
%objects% is between %object% and %object%
%objects% (is|are) not between %object% and %object%
```

Example:

```skript
if player's y-coordinate is between 50 and 60:
	send "Good place to mine"
```

**At least as big**

```
%objects% [(is|are)] ((greater|more|higher|bigger|larger) than or (equal to|the same as)|at least|above or equal to) %objects%
%objects% >= %objects%
```

Example:

```skript
if {money::%player%} >= 100:
	send "Rich"
```

**At most as big**

```
%objects% [(is|are)] ((less|lower|smaller) than or (equal to|the same as)|at most|below or equal to) %objects%
%objects% <= %objects%
```

Example:

```skript
if player's health <= 5:
	send "Careful"
```

**Is it bigger?**

```
%objects% [(is|are)] ((greater|more|higher|bigger|larger|above|later) than|above|after|older than) %objects%
%objects% (isn't|is not|aren't|are not) ((greater|more|higher|bigger|larger|above) than|above|after) %objects%
%objects% > %objects%
```

Example:

```skript
if {_x} is greater than 10:
	send "big"
```

**Is it smaller?**

```
%objects% [(is|are)] ((less|lower|smaller|fewer|earlier) than|below|before|younger than) %objects%
%objects% (isn't|is not|aren't|are not) ((less|lower|smaller|fewer) than|below|before) %objects%
%objects% < %objects%
```

Example:

```skript
if {_x} < 10:
	send "small"
```

**Are they the same? Upper and lower case don't matter. With `or` one of them is enough**

```
%objects% (is|are) neither [equal to] %objects%
%objects% (isn't|is not|aren't|are not|was not|wasn't) [equal to|the same as|one of] %objects%
%objects% (is|are|was|were|will be) [equal to|the same as|one of] %objects%
%objects% != %objects%
%objects% (==|=) %objects%
```

Example:

```skript
if player's gamemode is creative or spectator:
	send "You can fly"
```

## Functions that are always there

| Function | Gives | What it does | Example |
|---|---|---|---|
| `sign(n: number)` | number | 1 for numbers above 0, -1 below and 0 for 0. | `sign(-5)` |
| `cbrt(n: number)` | number | Cube root. | `cbrt(27)` |
| `hypot(a: number, b: number)` | number | The long side of a triangle with a right angle, and the way from one point to another. | `hypot(3, 4)` |
| `lerp(from: number, to: number, part: number)` | number | A number between two others: part 0 is the first, 1 the second, 0.5 the middle. | `lerp(10, 20, 0.5)` |
| `mapRange(n: number, from1: number, to1: number, from2: number, to2: number)` | number | Brings a number from one range into another, such as 0 to 20 into 0 to 100. | `mapRange(5, 0, 20, 0, 100)` |
| `roundTo(n: number, step: number)` | number | The next number that can be divided by step. | `roundTo(47, 5)` |
| `percent(part: number, whole: number)` | number | How many percent of the whole a part is. | `percent(5, 20)` |
| `gcd(a: number, b: number)` | number | The biggest whole number that divides both. | `gcd(12, 18)` |
| `toBase(n: number, base: number)` | text | A whole number in another number system: 2 is binary, 16 hexadecimal. | `toBase(255, 16)` |
| `fromBase(digits: text, base: number)` | number | Reads a number of another number system. | `fromBase("ff", 16)` |
| `hsv(hue: number, saturation: number = 100, brightness: number = 100)` | color | A colour by its place in the rainbow: hue goes from 0 (red) to 360, the others from 0 to 100. | `hsv(120)` |
| `mixColors(a: color, b: color, part: number = 0.5)` | color | A colour between two others; with part 0 it is the first, with 1 the second. | `mixColors(red, blue)` |
| `round(n: number, d: number = 0)` | number | Rounds; d is the number of decimals. | `round(5.678, 1)` |
| `floor(n: number)` | number | The next whole number below. | `floor(5.7)` |
| `ceil(n: number)` | number | The next whole number above. | `ceil(5.2)` |
| `ceiling(n: number)` | number | The same as ceil. | `ceiling(5.2)` |
| `abs(n: number)` | number | Without the minus. | `abs(-5)` |
| `sqrt(n: number)` | number | Square root. | `sqrt(16)` |
| `exp(n: number)` | number | e to the power of n. | `exp(1)` |
| `ln(n: number)` | number | Natural logarithm. | `ln(10)` |
| `sin(n: number)` | number | Sine of degrees. | `sin(90)` |
| `cos(n: number)` | number | Cosine of degrees. | `cos(90)` |
| `tan(n: number)` | number | Tangent of degrees. | `tan(45)` |
| `asin(n: number)` | number | Arc sine in degrees. | `asin(1)` |
| `acos(n: number)` | number | Arc cosine in degrees. | `acos(0)` |
| `atan(n: number)` | number | Arc tangent in degrees. | `atan(1)` |
| `atan2(y: number, x: number)` | number | Angle of a point in degrees. | `atan2(1, 1)` |
| `log(n: number, base: number = 10)` | number | Logarithm. | `log(100)` |
| `mod(a: number, b: number)` | number | What is left after dividing. | `mod(7, 3)` |
| `max(values: numbers)` | number | The biggest. | `max(1, 5, 3)` |
| `min(values: numbers)` | number | The smallest. | `min(1, 5, 3)` |
| `sum(values: numbers)` | number | All together. | `sum({points::*})` |
| `product(values: numbers)` | number | All multiplied. | `product(2, 3, 4)` |
| `average(values: numbers)` | number | The middle of all values. | `average({ratings::*})` |
| `median(values: numbers)` | number | The value in the middle of the sorted list. | `median(1, 2, 100)` |
| `clamp(n: number, min: number, max: number)` | number | Keeps a number between two others. | `clamp({_x}, 0, 20)` |
| `factorial(n: number)` | number | 1 * 2 * ... * n. | `factorial(5)` |
| `isNaN(n: number)` | boolean | Isn't it a real number, as after dividing 0 by 0? | `isNaN(0 / 0)` |
| `vector(x: number, y: number, z: number)` | vector | A vector. | `vector(0, 1, 0)` |
| `location(x: number, y: number, z: number, world: world = world "world", yaw: number = 0, pitch: number = 0)` | location | A place. | `location(0, 100, 0, world "world_nether")` |
| `world(name: text)` | world | A world by its name. | `world("world_nether")` |
| `date(year: number, month: number, day: number, hour: number = 0, minute: number = 0, second: number = 0)` | date | A date. | `date(2030, 1, 1)` |
| `rgb(red: number, green: number, blue: number)` | color | A colour. | `rgb(255, 128, 0)` |
| `calcExperience(level: number)` | number | How much experience is needed for a level. | `calcExperience(30)` |
| `player(name: text)` | player | Someone online by name. | `player("Notch")` |
| `offlineplayer(name: text)` | player | Someone by name who was here before. | `offlineplayer("Notch")` |
| `concat(values: objects)` | text | Puts everything together as one text. | `concat("a", 5)` |
| `formatNumber(n: number, decimals: number = 0)` | text | A number with commas. | `formatNumber(1234567)` |
