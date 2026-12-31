<p align="center"><img src="docs/images/gourd.svg" width="96" height="96" alt="The Gourd logo: an orange bottle gourd"></p>

<h1 align="center">Skript for Gourd</h1>

<p align="center">Change your Minecraft server by writing what should happen, in plain English.<br>No programming needed, and no restart. For the <a href="https://github.com/SoloHandCoder/gourd">Gourd</a> server.</p>

<p align="center">
  <a href="https://github.com/SoloHandCoder/gourd-skript/releases/latest"><img src="https://img.shields.io/github/v/release/SoloHandCoder/gourd-skript?label=version&color=d2691e" alt="Newest version"></a>
  <img src="https://img.shields.io/badge/Minecraft-26.4.1-3f7d2c" alt="Minecraft 26.4.1">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-555555" alt="License: MIT"></a>
</p>

<p align="center"><a href="https://github.com/SoloHandCoder/gourd-skript/releases/latest"><b>Download</b></a> · <a href="#install">Install</a> · <a href="https://solohandcoder.github.io/gourd-skript/"><b>Website with everything you can write</b></a> · <a href="#examples">Examples</a></p>

![A server in Minecraft with a sidebar made by a script, and the answer of the command /heal in the chat](docs/images/in-the-game.png)

```skript
on join:
	send "&aWelcome, %player%!" to player

command /heal:
	permission: my.heal
	trigger:
		set player's health to 10
		send "&dYou feel better."
```

Write a file, type `/skript reload`, and it works. The sidebar in the picture is a script as well.

## Install

**With the launcher** (Gourd 0.2.0 or newer): open **Plugins**, then **Discover plugins**, and click **Install** next to Skript. Done.

**By hand:**

1. Download `gourd_skript.wasm` from the [release page](https://github.com/SoloHandCoder/gourd-skript/releases/latest).
2. Put it into the folder `plugins` of your server.
3. Start the server. If it runs already, type `plugin reload` in its console.

Nothing has to be changed in `gourd.toml`.

## Your first script

1. Open the folder `plugins/Skript`. The plugin makes it at its first start.
2. Make a text file in it that ends with `.sk`, for example `hello.sk`, and copy the example from above into it. Lines are moved to the right with the Tab key.
3. Type `/skript reload` in the game (as an operator) or `skript reload` in the console.

> [!IMPORTANT]
> Don't make a second folder called `skript`. On Linux, `Skript` and `skript` are two different folders, and only one of them is read. If you already have `plugins/skript` and no other, keep it: it works, too.

If something is wrong, you are told the file, the line, and often what you may have meant:

```
hello.sk, line 2: I don't understand this line: sned "&aWelcome, %player%!" to player (did you mean "send ...
```

Everything else in the file still works.

## Everything you can write

The **[website](https://solohandcoder.github.io/gourd-skript/)** lists all events, effects, conditions and values: 715 entries with 1859 examples. It has a search and filters. Start with [Getting started](https://solohandcoder.github.io/gourd-skript/start.html).

<p align="center">
<a href="https://solohandcoder.github.io/gourd-skript/">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/website-dark.png">
  <img src="docs/images/website-light.png" alt="The website: a search for boss bar, and an example to copy">
</picture></a>
</p>

The same list, with a short course, is in [docs/SYNTAX.md](docs/SYNTAX.md). Without internet, download this repository and open `website/index.html` in a browser.

## Examples

Copy any of these from [`examples`](examples) into `plugins/Skript`:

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
| [parkour.sk](examples/parkour.sk) | a parkour with a timer, checkpoints and best times |
| [warps.sk](examples/warps.sk) | places for everybody: `/setwarp`, `/warp`, and a menu with `/warps` |
| [kill_streak.sk](examples/kill_streak.sk) | counts kills on the side board and gives rewards |
| [lucky_block.sk](examples/lucky_block.sk) | a block with a good or bad surprise |
| [crates.sk](examples/crates.sk) | a chest with prizes that opens with a key |
| [land_claims.sk](examples/land_claims.sk) | land of your own: `/claim`, `/trust` |
| [battle.sk](examples/battle.sk) | the last one wins, and the world border comes closer |
| [vein_miner.sk](examples/vein_miner.sk) | whole trees and veins of ore at once |
| [afk.sk](examples/afk.sk) | shows who is away and kicks them after a while |

<p align="center"><img src="docs/images/shop.png" width="420" alt="The menu of shop.sk with planks, steaks, a pickaxe and a diamond"></p>

<p align="center"><sub><code>/shop</code> from shop.sk</sub></p>

## Commands

Only operators can use them. `/sk` is short for `/skript`.

| Command | What it does |
|---|---|
| `/skript reload` | loads all scripts again; `/skript reload shop` only `shop.sk` |
| `/skript disable shop` | turns a script off. Its file is called `-shop.sk` then: a `-` in front of the name of a file or folder always turns it off |
| `/skript enable shop` | turns it on again |
| `/skript list` | the scripts that are on and off |
| `/skript info shop` | events, commands and mistakes of a script |

## Files and permissions

| In `plugins/Skript` | |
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

This plugin is made after [SkriptLang](https://github.com/SkriptLang/Skript) for Java servers and understands the same language. It is a new program and contains nothing of the original. Many scripts for the original work here without a change, but not all:

- Addons for Skript (`.jar` files) don't work. The most used things of a few are built in: side boards, tab list, menus, boss bars and holograms.
- Java code in scripts (skript-reflect), databases and web requests don't exist.
- A script that runs for more than about half a second without a `wait` is stopped, so that the server doesn't freeze.
- A command in a script must not have the name of a command of the game that effects use, such as `/tick` or `/attribute`. You are warned then.
- What Gourd itself can't do yet gives an error with the line, never silence.

<details>
<summary><b>Smaller differences</b></summary>

- `hide player` ends when one of the two leaves the server. Hidden players can still be heard, and their chat can be seen.
- Kills and damage that a script does itself reach `on death` and `on damage` a moment later: the event runs, but can't be cancelled or changed there.
- Drops can only be changed for blocks that players break and for deaths that a script didn't cause itself.
- An ender chest opens only for its owner. Scripts can see and change it for everyone who is online.
- Tags that a script makes with `register` belong to the plugin: the game's own recipes and rules don't know them.
- Names above mobs are always visible; and Gourd has no worlds besides the overworld, the Nether and the End.

</details>

## For developers

<details>
<summary><b>Build it yourself</b></summary>

You need [Rust](https://rustup.rs). The file `gourd_skript.wasm` is in `target/wasm32-unknown-unknown/release` afterwards:

```bash
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
```

</details>

<details>
<summary><b>Add something to the language, run the tests</b></summary>

One table describes the whole language; see [`src/table`](src/table). A new effect is one row:

```rust
t.effect(&["kill %entities%"], "Kills mobs or players.", "kill the target", |c| c.entities(0).iter().for_each(|e| e.kill()));
```

- `cargo test` checks the language, every example in the table and in these texts, and that `docs/SYNTAX.md` fits the table.
- `UPDATE_GUIDE=1 cargo test guide` writes `docs/SYNTAX.md` and `website/syntax.js` anew.
- New rows need at least two examples in [`src/site/examples`](src/site/examples), better three. `cargo test` names the rows without them, and loads every example. How the files look stands at the top of [`src/site/mod.rs`](src/site/mod.rs).
- `cargo test --manifest-path server-tests/Cargo.toml` plays with the plugin on a real server. It builds all of Gourd.

</details>

<details>
<summary><b>Publish the website</b></summary>

After a change, open Actions on GitHub, then Website, and press "Run workflow". Or let it run after each push; see [`pages.yml`](.github/workflows/pages.yml).

</details>

## More for Gourd

| Project | What it does |
|---|---|
| [Gourd](https://github.com/SoloHandCoder/gourd) | the Minecraft server itself, with its launcher |
| [Simple Voice Chat](https://github.com/SoloHandCoder/gourd-simple-voice-chat) | players hear who is near |
| [ViaVersion](https://github.com/SoloHandCoder/gourd-viaversion) | older versions of Minecraft can join |
| [Geyser](https://github.com/SoloHandCoder/gourd-geyser) | Bedrock Edition can join, from phones, consoles and Windows |

## License

[MIT](LICENSE). The fonts of the website are under the [SIL Open Font License](website/fonts).

Not made or approved by SkriptLang, Mojang or Microsoft.
