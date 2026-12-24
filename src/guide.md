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
{{CONTENTS}}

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
{{TABLE}}
