# Skript for Gourd

Change your Minecraft server by writing what should happen, in plain English. No programming needed, and no restart: write a
file, type `/skript reload`, and it works.

```skript
on join:
	send "&aWelcome, %player%!" to player

command /heal:
	permission: my.heal
	trigger:
		set player's health to 10
		send "&dYou feel better."
```

It is made after [SkriptLang](https://github.com/SkriptLang/Skript) for Java servers and understands the same language, but it
is a new program for [Gourd](https://github.com/SoloHandCoder/gourd) and contains nothing of the original. Many scripts for the
original work here without a change; see [what is different](#what-is-different).

## Install

1. Download `gourd_skript.wasm` from the [release page](https://github.com/SoloHandCoder/gourd-skript/releases/latest).
2. Put it into the folder `plugins` of your server.
3. Start the server. If it runs already, type `plugins reload` in its console.

Nothing has to be changed in `gourd.toml`.

**To build it yourself** you need [Rust](https://rustup.rs). The file is in `target/wasm32-unknown-unknown/release` afterwards:

```
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
```

## Your first script

1. Make the folder `plugins/skript` if it isn't there.
2. Make a text file in it that ends with `.sk`, for example `plugins/skript/hello.sk`, and copy the example from above into it.
   Lines are moved to the right with the Tab key.
3. Type `/skript reload` in the game (as an operator) or `skript reload` in the console.

If something is wrong, you are told the file, the line, and often what you may have meant:

```
hello.sk, line 2: I don't understand this line: sned "&aWelcome, %player%!" to player (did you mean "send ...
```

Everything else in the file still works.

**[Everything you can write](docs/SYNTAX.md)**: a short course, and the list of all events, effects, conditions and values, each
with an example.

**The website** has the same list with a search, filters and several examples for everything. Download this repository and open
[`website/index.html`](website) in a browser; it needs no internet and no server.

## Examples

Copy any of these from [`examples`](examples) into `plugins/skript`:

| File | What it does |
|---|---|
| [welcome.sk](examples/welcome.sk) | greets players, gives new ones a kit, `/seen` |
| [sidebar.sk](examples/sidebar.sk) | side board, and header, footer and names in the tab list |
| [economy.sk](examples/economy.sk) | money: `/balance`, `/pay`, `/top`, `/eco` |
| [shop.sk](examples/shop.sk) | a shop in a chest menu, with the money of economy.sk |
| [homes.sk](examples/homes.sk) | `/sethome`, `/home`, `/delhome`, `/homes` |
| [protection.sk](examples/protection.sk) | nobody builds or fights at the spawn |
| [moderation.sk](examples/moderation.sk) | `/mute`, `/warn`, `/freeze`, no bad words, no spam |
| [magic_wand.sk](examples/magic_wand.sk) | an item that throws fire, strikes lightning and heals |
| [mob_arena.sk](examples/mob_arena.sk) | waves of monsters with a boss bar and a reward |
| [daily_reward.sk](examples/daily_reward.sk) | a present every day |
| [announcements.sk](examples/announcements.sk) | news every five minutes, `/announce` |

## Commands

| Command | What it does |
|---|---|
| `/skript reload` | loads all scripts again; `/skript reload shop` only `shop.sk` |
| `/skript disable shop` | turns a script off. Its file is called `-shop.sk` then: a `-` in front of the name of a file or folder always turns it off |
| `/skript enable shop` | turns it on again |
| `/skript list` | the scripts that are on and off |
| `/skript info shop` | events, commands and mistakes of a script |

`/sk` is short for `/skript`. Only operators can use them.

## Files

| In `plugins/skript` | |
|---|---|
| `*.sk`, also in folders | your scripts |
| `variables` | what scripts remember. It is saved all the time, so a crash loses nothing. Make copies of the whole folder, and don't change it while the server runs |
| `logs` | what `log "..." to file "..."` wrote |
| `config.toml` | your time zone, and the number of players for `%max players%` |

If a command has a `permission:`, operators can use it. Give it to others in `plugins/permissions.toml`:

```toml
everyone = ["my.heal"]

[players]
Alice = ["economy.*", "moderation.*"]
```

## What is different

- Addons for Skript (`.jar` files) don't work. The most used things of a few are built in: side boards, tab list, menus,
  boss bars and holograms.
- Java code in scripts (skript-reflect), databases and web requests don't exist.
- `hide player` ends when one of the two leaves the server. Hidden players can still be heard, and their chat can be seen.
- Kills and damage that a script does itself reach `on death` and `on damage` a moment later: the event runs, but can't be
  cancelled or changed there.
- Drops can only be changed for blocks that players break and for deaths that a script didn't cause itself.
- An ender chest opens only for its owner. Scripts can see and change it for everyone who is online.
- Tags that a script makes with `register` belong to the plugin: the game's own recipes and rules don't know them.
- Names above mobs are always visible; and Gourd has no worlds besides the overworld, the Nether and the End.
- A script that runs for more than about half a second without a `wait` is stopped, so that the server doesn't freeze.
- What Gourd itself can't do yet gives an error with the line, never silence.

## For developers

One table describes the whole language; see [`src/table`](src/table). A new effect is one row:

```rust
t.effect(&["kill %entities%"], "Kills mobs or players.", "kill the target", |c| c.entities(0).iter().for_each(|e| e.kill()));
```

- `cargo test` checks the language, every example in the table and in these texts, and that `docs/SYNTAX.md` fits the table.
- `UPDATE_GUIDE=1 cargo test guide` writes `docs/SYNTAX.md` and `website/syntax.js` anew.
- New rows need at least two examples in [`src/site/examples`](src/site/examples), better three. `cargo test` names the rows
  without them, and loads every example. How the files look stands at the top of [`src/site/mod.rs`](src/site/mod.rs).
- `cargo test --manifest-path server-tests/Cargo.toml` plays with the plugin on a real server. It builds all of Gourd.

### The website on GitHub Pages

Pages is free for public repositories only. Once this one is public:

1. On GitHub, open Settings, then Pages, and choose "GitHub Actions" as the source.
2. Open Actions, then Website, and press "Run workflow". After a minute the address stands there.

Do step 2 again after changes, or let it run after each push; see [`pages.yml`](.github/workflows/pages.yml).

MIT license; the fonts of the website are under the [SIL Open Font License](website/fonts). Not made or approved by Mojang or SkriptLang.
