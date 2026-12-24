//! Scripts on a real server, with bots as players.
use gourd_bot::{Bot, TestServer};
use gourd_data::packet::play_c2s as c2s;
use gourd_data::packet::play_s2c as s2c;
use gourd_data::state;
use gourd_protocol::{Packet, Reader};
use gourd_server::commands::Source;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, OnceLock};

const TARGET: &str = "wasm32-unknown-unknown";
fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap()
}
fn plugin() -> &'static Path {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        let out = Command::new(env!("CARGO")).args(["build", "--release", "--target", TARGET]).current_dir(repo()).env_remove("CARGO_TARGET_DIR").output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        repo().join("target").join(TARGET).join("release/gourd_skript.wasm")
    })
}

/// A plugin folder of its own, deleted at the end.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str, scripts: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!("gourd-skript-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("skript")).unwrap();
        std::fs::copy(plugin(), dir.join("gourd-skript.wasm")).unwrap();
        let f = Self(dir);
        scripts.iter().for_each(|(n, s)| f.write(n, s));
        f
    }
    fn write(&self, name: &str, text: &str) {
        let path = self.0.join("skript").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    /// The same files somewhere else, as they are at this moment: what a crash leaves.
    fn copy(&self, name: &str) -> Self {
        let to = Self::new(name, &[]);
        fn copy(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).unwrap();
            for e in std::fs::read_dir(from).unwrap().flatten() {
                let to = to.join(e.file_name());
                if e.path().is_dir() { copy(&e.path(), &to) } else { drop(std::fs::copy(e.path(), to)) }
            }
        }
        copy(&self.0, &to.0);
        to
    }
    fn start(&self, op: u8) -> TestServer {
        let dir = self.0.to_string_lossy().into_owned();
        TestServer::with(
            |c| {
                c.plugin_dir = dir;
                c.default_op_level = op.into();
                c.gamemode = "survival".into();
            },
            |s| {
                let hurt = |s: &mut gourd_server::Server, source: Source, _: Vec<String>| {
                    if let Source::Player(p) = source {
                        let cause = gourd_server::survival::Cause::new(gourd_data::damage_type::LAVA);
                        gourd_server::survival::hurt(s, p, 6.0, cause);
                    }
                };
                s.commands.register_dynamic("hurtme".into(), String::new(), 0, vec![], Arc::new(hurt));
            },
        )
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
/// With one script; waits until it is loaded.
fn play(name: &str, script: &str) -> (Folder, TestServer, Bot) {
    let f = Folder::new(name, &[("test.sk", script)]);
    let s = f.start(4);
    let mut b = ready(&s, "Alice");
    b.command("skript info test");
    says(&mut b, "test.sk: 0 mistakes");
    (f, s, b)
}
fn ready(s: &TestServer, name: &str) -> Bot {
    let mut b = Bot::join(s.addr, name).unwrap();
    // scripts are loaded in the first ticks
    for _ in 0..50 {
        b.log.clear();
        b.command("skript info");
        if b.wait_message("ticks per second").is_ok() {
            let log = std::mem::take(&mut b.log);
            if !log.iter().any(|p| String::from_utf8_lossy(&p.1).contains("0 scripts")) {
                return b;
            }
        }
        b.idle(50).unwrap();
    }
    panic!("no script was loaded");
}
#[track_caller]
fn says(b: &mut Bot, text: &str) {
    b.wait_message(text).unwrap();
}
/// Runs a command and waits for an answer.
#[track_caller]
fn asks(b: &mut Bot, command: &str, answer: &str) {
    b.command(command);
    says(b, answer);
}
/// Waits for a packet with some text in it.
#[track_caller]
fn packet(b: &mut Bot, id: i32, text: &str) {
    let r = b.wait_for(|i, d| ((i == id || id < 0) && d.windows(text.len()).any(|w| w == text.as_bytes())).then_some(()));
    assert!(r.is_ok(), "no packet {id} with {text:?}");
}
fn window(b: &mut Bot) -> i32 {
    b.wait_for(|id, d| (id == s2c::OPEN_SCREEN).then(|| Reader::new(d).varint().unwrap())).unwrap()
}
fn click(b: &mut Bot, window: i32, slot: i16) {
    b.send(Packet::new(c2s::CONTAINER_CLICK).varint(window).varint(0).i16(slot).u8(0).varint(0).varint(0).bool(false));
}

#[test]
fn how_the_server_does() {
    let script = r#"
command /perf:
	trigger:
		wait 1 second
		if all:
			tps is between 1 and 20
			mspt > 0
			ram > 5
			ram < total ram
			free ram < total ram
			total memory > 100
		then:
			send "all fine"
		send "TPS %tps%, MSPT %mspt%, RAM %ram% of %max ram% MB, free %server free memory%"
"#;
    let (_f, _s, mut b) = play("performance", script);
    asks(&mut b, "perf", "all fine");
    says(&mut b, " MB, free ");
}

#[test]
fn text_in_gradients() {
    let script = r#"
command /tags:
	trigger:
		send "<gradient:#102030:#405060>%player%</gradient>"
command /two <color> <color>:
	trigger:
		send "xy" in gradient from arg-1 to arg-2
"#;
    let (_f, _s, mut b) = play("gradient", script);
    b.command("tags");
    packet(&mut b, s2c::SYSTEM_CHAT, "#102030");
    asks(&mut b, "tags", "#405060");
    asks(&mut b, "two red blue", "#5555ff");
}

#[test]
fn commands_with_arguments() {
    let script = r#"
command /add <number> [<number=5>]:
	aliases: /plus
	usage: /add <number> [number]
	trigger:
		send "sum is %arg-1 + arg-2%"

command /secret:
	permission: my.secret
	permission message: &cNot for you, %player%
	trigger:
		send "the secret"

command /slow:
	cooldown: 1 hour
	trigger:
		send "first time"

command /greet <player> [<text>]:
	trigger:
		send "Hello %arg-1%: %arg-2 ? "nothing"%" to arg-1
		sender is a player
		message "sent by %sender%" to console and player

function twice(n: number) :: number:
	return {_n} * 2
command /twice <number>:
	executable by: players
	trigger:
		make player execute command "/add %twice(arg-1)%"
"#;
    let f = Folder::new("commands", &[("test.sk", script)]);
    let s = f.start(0);
    let mut a = Bot::join(s.addr, "Alice").unwrap();
    // no operator, so no /skript: wait for the command itself
    for _ in 0..100 {
        a.command("add 1 2");
        if a.wait_message("sum is 3").is_ok() {
            break;
        }
    }
    asks(&mut a, "add 1", "sum is 6");
    asks(&mut a, "plus 1.5 2", "sum is 3.5");
    asks(&mut a, "add x", "How to use it");
    asks(&mut a, "secret", "Not for you, Alice");
    asks(&mut a, "slow", "first time");
    asks(&mut a, "slow", "Please wait");
    asks(&mut a, "greet Alice", "Hello Alice: nothing");
    says(&mut a, "sent by Alice");
    asks(&mut a, "greet Alice good day", "Hello Alice: good day");
    asks(&mut a, "twice 4", "sum is 13");
}

const COUNT: &str = r#"
variables:
	{count} = 10
on load:
	send "loaded with %{count}%" to all players
command /count:
	trigger:
		add 1 to {count}
		add 1 to {-memory}
		set {_local} to {_local} + 1
		set {homes::%uuid of player%::Base} to location of player
		set {things::item} to diamond sword of sharpness 3 named "&bFoo"
		set {things::who} to player
		set {things::when} to 5 minutes
		delete {things::gone}
		send "count %{count}% memory %{-memory}% local %{_local}%"
command /show:
	trigger:
		send "%{things::*}% | %indices of {homes::%uuid of player%::*}% | %{things::item}'s name% | %whether {THINGS::Who} is player%"
command /wipe:
	trigger:
		delete {things::*}
		send "wiped %whether {things::*} is set%"
"#;
#[test]
fn variables_survive_everything() {
    let (f, mut s, mut a) = play("variables", COUNT);
    asks(&mut a, "count", "count 11 memory 1 local 1");
    asks(&mut a, "count", "count 12 memory 2 local 1");
    // the saved item in the order of the names: item, when, who
    asks(&mut a, "show", "| base | Foo | true");
    // loading again keeps them, also those in memory
    asks(&mut a, "skript reload test", "loaded with 12");
    asks(&mut a, "count", "count 13 memory 3 local 1");
    // a crash: the server never gets to stop
    a.idle(100).unwrap();
    let crashed = f.copy("crashed");
    s.stop();
    drop(a);
    let s = f.start(4);
    let mut a = ready(&s, "Alice");
    asks(&mut a, "count", "count 14 memory 1 local 1");
    asks(&mut a, "show", "| base | Foo | true");
    asks(&mut a, "wipe", "wiped false");
    drop((a, s));
    let s = crashed.start(4);
    let mut a = ready(&s, "Alice");
    asks(&mut a, "show", "5 minutes");
    asks(&mut a, "count", "count 14 memory 1");
    drop((a, s));
    // a crash in the middle of writing leaves half a line
    let dir = crashed.0.join("skript/variables");
    let last = std::fs::read_dir(&dir).unwrap().flatten().map(|f| f.path()).filter(|p| p.to_string_lossy().contains("new-")).max_by_key(|p| p.metadata().unwrap().modified().unwrap());
    let last = last.unwrap();
    let mut text = std::fs::read(&last).unwrap();
    text.extend(b"count\t{\"");
    std::fs::write(&last, text).unwrap();
    let s = crashed.start(4);
    let mut a = ready(&s, "Alice");
    asks(&mut a, "count", "count 15 memory 1");
}

#[test]
fn side_board_tab_list_titles_and_bars() {
    let script = r#"
command /screen:
	trigger:
		set title of player's scoreboard to "&6&lBoard title"
		set line 1 of player's scoreboard to "&7Line one"
		set line 2 of player's scoreboard to "Line two"
		set tab list header of player to "Head of the list"
		set tab list footer of player to "Foot of the list"
		set tab list name of player to "&cTabname"
		send title "Big words" with subtitle "small words" to player for 2 seconds with fade in 1 tick and fade out 1 tick
		send action bar "Over the hotbar" to player
		create red boss bar titled "The boss bar" for player
		play sound "entity.player.levelup" to player
command /change:
	trigger:
		set line 1 of player's scoreboard to "Another line"
		delete line 2 of player's scoreboard
"#;
    let (_f, _s, mut a) = play("screen", script);
    a.command("screen");
    let want = [
        (s2c::SET_OBJECTIVE, "Board title"),
        (s2c::SET_SCORE, "Line one"),
        (s2c::SET_SCORE, "Line two"),
        (s2c::TAB_LIST, "Head of the list"),
        (s2c::TAB_LIST, "Foot of the list"),
        (s2c::PLAYER_INFO_UPDATE, "Tabname"),
        (s2c::SET_TITLE_TEXT, "Big words"),
        (s2c::SET_ACTION_BAR_TEXT, "Over the hotbar"),
        (s2c::BOSS_EVENT, "The boss bar"),
    ];
    let mut left: Vec<_> = want.to_vec();
    let all = a.wait_for(|id, d| {
        left.retain(|(i, t)| *i != id || !d.windows(t.len()).any(|w| w == t.as_bytes()));
        left.is_empty().then_some(())
    });
    assert!(all.is_ok(), "missing: {left:?}");
    a.command("change");
    packet(&mut a, s2c::SET_SCORE, "Another line");
}

#[test]
fn chest_menus() {
    let script = r#"
command /menu:
	trigger:
		set {_m} to chest inventory named "&8Pick one" with 3 rows
		set slot 11 of {_m} to diamond named "&bShiny" with lore "&7Click me"
		open {_m} to player
on inventory click:
	name of event-inventory is "&8Pick one"
	cancel event
	send "clicked %index of event-slot% with %name of event-item%"
	set slot 12 of event-inventory to emerald named "Changed"
	if index of event-slot is 12:
		close player's inventory
on inventory close:
	send "closed %name of event-inventory%"
"#;
    let (_f, _s, mut a) = play("menus", script);
    a.command("menu");
    let w = window(&mut a);
    packet(&mut a, s2c::CONTAINER_SET_CONTENT, "Shiny");
    click(&mut a, w, 11);
    says(&mut a, "clicked 11 with Shiny");
    click(&mut a, w, 12);
    says(&mut a, "clicked 12 with Changed");
    says(&mut a, "closed Pick one");
}

#[test]
fn events_can_be_cancelled_and_changed() {
    let script = r#"
on break of grass block:
	cancel event
	send "not the grass"
on break of dirt:
	cancel drops
	send "gone without drops"
on place of stone:
	send "placed %event-block% at %y-coordinate of event-block%"
on damage:
	broadcast "any %victim% %damage cause% %damage%"
on damage of player:
	damage cause is lava
	send "hurt by %damage cause% for %damage%"
	set damage to 1
	send "now %damage%"
	wait 1 tick
	send "health %health of victim%"
on chat:
	if message contains "secret":
		cancel event
		send "shh"
	else:
		set chat format to "[%player%] %message%!"
on command "/kill":
	cancel event
	send "no killing"
on sneak toggle:
	send "sneaks"
command /dirt:
	trigger:
		set block at location(8, -61, 8, world "world") to dirt
		send "dirt %block at location(8, -61, 8, world "world")%"
command /give1:
	trigger:
		give player 3 stone
		send "has %amount of stone in player's inventory% stone"
on respawn:
	send "back again"
on death of player:
	set death message to "%victim% fell over because of %damage cause%"
command /weak:
	trigger:
		set player's health to 0.5
		ignite player for 20 seconds
		send "on fire"
"#;
    let (_f, _s, mut a) = play("events", script);
    let there = (8, -61, 7);
    a.command("tp 8 -60 8");
    a.wait(s2c::PLAYER_POSITION).unwrap();
    a.dig(0, there, 1);
    a.idle(1500).unwrap();
    a.dig(3, there, 1);
    says(&mut a, "not the grass");
    assert_eq!(a.wait_block(there).unwrap(), state::GRASS_BLOCK);
    asks(&mut a, "dirt", "dirt dirt");
    asks(&mut a, "give1", "has 3 stone");
    a.chat("this is secret");
    says(&mut a, "shh");
    a.chat("hello");
    says(&mut a, "[Alice] hello!");
    asks(&mut a, "kill Alice", "no killing");
    asks(&mut a, "hurtme", "hurt by lava for 3");
    says(&mut a, "now 1");
    says(&mut a, "health 9");
    asks(&mut a, "weak", "on fire");
    says(&mut a, "Alice fell over because of burn");
}

#[test]
fn mistakes_are_shown_with_line_and_hint() {
    let f = Folder::new("mistakes", &[("good.sk", "command /good:\n\ttrigger:\n\t\tsend \"works\"\n"), ("-off.sk", "command /off:\n\ttrigger:\n\t\tsend \"was off\"\n")]);
    let s = f.start(4);
    let mut a = ready(&s, "Alice");
    asks(&mut a, "good", "works");
    f.write("sub/bad.sk", "on join:\n\tsend \"a\" to player\n\n\tbrodcast \"hi\"\ncommand /fine:\n\ttrigger:\n\t\tsend \"fine\"\n");
    a.command("skript reload bad");
    says(&mut a, "sub/bad.sk, line 4: ");
    says(&mut a, "1 mistake");
    asks(&mut a, "fine", "fine");
    asks(&mut a, "skript list", "-off.sk");
    asks(&mut a, "skript enable off", "off.sk loaded");
    asks(&mut a, "off", "was off");
    assert!(f.0.join("skript/off.sk").exists() && !f.0.join("skript/-off.sk").exists());
    asks(&mut a, "skript disable good", "good.sk is off now");
    assert!(f.0.join("skript/-good.sk").exists());
    asks(&mut a, "skript info bad", "/fine");
    asks(&mut a, "skript reload nothing", "there is no script");
    f.write("sub/bad.sk", "command /fine:\n\ttrigger:\n\t\tsend \"new text\"\n");
    asks(&mut a, "skript reload", "no mistakes");
    asks(&mut a, "fine", "new text");
}

#[test]
fn a_script_cannot_freeze_the_server() {
    let script = r#"
command /forever:
	trigger:
		send "starting"
		while true is true:
			add 1 to {-n}
command /big:
	trigger:
		set {_x} to "0123456789"
		loop 60 times:
			set {_x} to "%{_x}%%{_x}%"
		send "still here"
command /self:
	trigger:
		execute player command "/self"
command /list:
	trigger:
		loop 100000000 times:
			set {-big::%loop-number%} to "some text that needs memory"
command /alive:
	trigger:
		send "alive"
every tick:
	loop 1000000 times:
		add 1 to {-m}
"#;
    let (_f, _s, mut a) = play("freeze", script);
    for c in ["forever", "big", "self", "list", "forever", "forever"] {
        a.command(c);
        asks(&mut a, "alive", "alive");
    }
    asks(&mut a, "skript info", "1 scripts");
}

#[test]
fn waiting_and_repeating() {
    let script = r#"
every 10 ticks:
	add 1 to {-ticks}
	{-ticks} is 3
	broadcast "third time"
command /later:
	trigger:
		set {_x} to 1
		wait 5 ticks
		add 1 to {_x}
		wait until {-go} is set
		send "x is %{_x}%"
command /go:
	trigger:
		set {-go} to true
on quit:
	broadcast "bye %player%"
on first join:
	broadcast "new %player%"
on join:
	set join message to "&eHi %player%"
	apply speed 2 to player for 1 minute
"#;
    let (_f, s, mut a) = play("waiting", script);
    a.command("later");
    a.command("go");
    says(&mut a, "x is 2");
    let mut b = Bot::join(s.addr, "Bobby").unwrap();
    says(&mut a, "new Bobby");
    says(&mut a, "Hi Bobby");
    b.idle(50).unwrap();
    drop(b);
    says(&mut a, "bye Bobby");
}

#[test]
fn mobs_blocks_and_worlds() {
    let script = r#"
command /mobs:
	trigger:
		spawn 2 zombies at location(12, -60, 12, world "world")
		spawn a cow at location(10, -60, 10, world "world"):
			set display name of event-entity to "&aBessie"
			set max health of event-entity to 20
			set health of event-entity to 20
		set {_cow} to last spawned entity
		send "%{_cow}'s name% has %health of {_cow}%"
		send "%size of all zombies in radius 20 of location(12, -60, 12, world "world")% zombies"
		kill all zombies
		wait 2 seconds
		send "%size of all zombies in radius 20 of location(12, -60, 12, world "world")% left"
command /blocks:
	trigger:
		set {_a} to location(2, -60, 2, world "world")
		set {_b} to location(4, -58, 4, world "world")
		set all blocks between {_a} and {_b} to gold block
		set {_n} to 0
		loop blocks between {_a} and {_b}:
			loop-block is gold block
			add 1 to {_n}
		send "%{_n}% gold"
command /world:
	trigger:
		set time of world "world" to 7:00
		set weather to rain
		send "it is %time in world "world"% in %world of player%, %distance between location(0, 0, 0) and location(3, 4, 0)% apart"
on load:
	set {-a::*} to 1, 2 and 3
command /potion:
	trigger:
		apply strength 2 to player for 10 seconds
		if player has strength:
			send "strong"
		set player's food level to 5
		set player's level to 7
		set gamemode of player to creative
		send "%player's food level% %player's level% %player's gamemode%"
command /more:
	trigger:
		if player is in world "world":
			send "in the overworld"
		remove strength from the potion effects of player
		if player doesn't have strength:
			send "weak"
		set {_i} to stone with lore "one" and "two"
		set line 2 of lore of {_i} to "new"
		send "lore %lore of {_i}%"
		set {_n} to 0
		loop blocks above location(0, 310, 0, world "world"):
			add 1 to {_n}
		send "%{_n}% above, %size of offline players% known"
		make player execute command "/hungry"
command /hungry:
	trigger:
		set food level of player to 7
		wait 3 ticks
		set {-no hunger} to true
		set {_was} to food level of player
		wait until {-asked} is set for 5 seconds
		wait 2 ticks
		if food level of player is {_was}: # peaceful worlds fill it slowly, and the event stops that
			send "food is kept"
on food level change:
	{-no hunger} is set
	cancel event
	set {-asked} to true
"#;
    let (_f, _s, mut a) = play("mobs", script);
    asks(&mut a, "mobs", "Bessie has 20");
    says(&mut a, "2 zombies");
    says(&mut a, "0 left");
    asks(&mut a, "blocks", "27 gold");
    asks(&mut a, "world", "it is 7:00 in world, 5 apart");
    asks(&mut a, "potion", "strong");
    says(&mut a, "5 7 creative");
    asks(&mut a, "more", "in the overworld");
    says(&mut a, "weak");
    says(&mut a, "lore one and new");
    says(&mut a, "9 above, 1 known");
    says(&mut a, "food is kept");
}

#[test]
fn chests_signs_and_drops() {
    let script = r#"
command /chest:
	trigger:
		set {_b} to block at location(3, -60, 3, world "world")
		set block at {_b} to chest
		add 5 diamonds and 70 dirt to inventory of {_b}
		set slot 26 of inventory of {_b} to stick
		remove 2 diamonds from {_b}
		send "has %amount of diamond in inventory of {_b}% %number of items in {_b}'s inventory%"
		loop items in inventory of {_b}:
			add 1 to {_n::%loop-item%}
		send "kinds %indices of {_n::*}%"
		loop all dirt in inventory of {_b}:
			set loop-slot to gold ingot
		if {_b} contains 2 gold ingots:
			send "gold %amount of dirt in inventory of {_b}%"
		if inventory of {_b} can hold 1400 stone:
			send "holds"
		if inventory of {_b} can hold 1500 stone:
			send "wrong"
		open {_b}'s inventory to player
		wait 2 ticks
		send "looks at %player's current inventory% %size of viewers of {_b}'s inventory%"
		clear inventory of {_b}
		if inventory of {_b} is empty:
			send "all gone"
		add 3 apples to player's ender chest
		send "ender %amount of apple in player's ender chest%"
command /sign:
	trigger:
		set {_b} to block at location(5, -60, 5, world "world")
		set block at {_b} to oak sign
		set line 1 of {_b} to "&2[Heal]"
		set the second line of the back side of {_b} to "back"
		make {_b} have glowing text
		if {_b} has glowing text:
			send "glows %uncolored line 1 of {_b}% %line 2 of back of {_b}% %number of lines of {_b}%"
on sign change:
	if line 1 is "no":
		cancel event
		send "not allowed"
	else:
		set line 1 to "&4%line 1%!"
		wait 2 ticks
		send "wrote %join lines of event-block with ","%"
command /torch <text>:
	trigger:
		set {-what} to arg-1
		set block at location(8, -60, 8, world "world") to torch
		send "drops here %drops of block at location(8, -60, 8, world "world")%"
on break of torch:
	send "drops %drops% and %experience%"
	if {-what} is "none":
		cancel drops
	else if {-what} is "more":
		add 2 diamonds to drops
		remove torch from drops
		set experience to 9
	send "then %drops% and %experience%"
on item spawn:
	broadcast "comes %event-item%"
on death of cow:
	set drops to 4 emeralds
command /cow:
	trigger:
		clear all dropped items
		spawn cow at location(10, -60, 10, world "world")
		send "a cow"
on swap hands:
	cancel event
	send "keeps %event-item%"
"#;
    let (_f, _s, mut a) = play("chests", script);
    asks(&mut a, "chest", "has 3 4");
    says(&mut a, "gold 0");
    says(&mut a, "holds");
    window(&mut a);
    says(&mut a, "looks at inventory of chest 1");
    says(&mut a, "all gone");
    says(&mut a, "ender 3");
    assert!(!a.log.iter().any(|p| String::from_utf8_lossy(&p.1).contains("wrong")));
    asks(&mut a, "sign", "glows [Heal] back 4");
    a.command("tp 5 -60 7");
    a.wait(s2c::PLAYER_POSITION).unwrap();
    let write = |a: &mut Bot, first: &str| {
        a.click_block((5, -60, 5), 1);
        a.wait(s2c::OPEN_SIGN_EDITOR).unwrap();
        a.send(Packet::new(c2s::SIGN_UPDATE).pos((5, -60, 5)).string(first).string("two").string("").string("&a").varint(1));
    };
    write(&mut a, "no");
    says(&mut a, "not allowed");
    write(&mut a, "yes");
    says(&mut a, "wrote yes!,two,,&a");
    let torch = |a: &mut Bot, what: &str, says_: &str| {
        asks(a, &format!("torch {what}"), "drops here torch");
        a.dig(0, (8, -60, 8), 1);
        says(a, "drops torch and 0");
        says(a, says_);
    };
    torch(&mut a, "none", "then <none> and");
    torch(&mut a, "more", "then 2 diamond");
    says(&mut a, "comes 2 diamond");
    asks(&mut a, "cow", "a cow");
    asks(&mut a, "kill @e[type=cow]", "comes 4 emerald");
    a.dig(8, (0, 0, 0), 0);
    says(&mut a, "keeps ");
}

#[test]
fn hidden_players_and_tab() {
    let script = r#"
command /vanish:
	trigger:
		hide player from all players
		send "hidden"
command /back:
	trigger:
		reveal player to all players
command /see <player>:
	trigger:
		if player can see arg-1:
			send "sees %hidden players of player%"
		else:
			send "misses %hidden players of player%"
command /warp:
	subcommand set <text>:
		permission: warp.set
		trigger:
			send "set %arg-1%"
	subcommand <text> [<player>]:
		suggestions:
			set suggestions of arg-1 to "spawn" and "shop"
		trigger:
			send "off to %arg-1% %arg-2%"
on tab complete of "/warp":
	remove "shop" from tab completions
	add "sea" to tab completions
"#;
    let (_f, s, mut a) = play("hidden", script);
    let mut b = Bot::join(s.addr, "Bobby").unwrap();
    let complete = |b: &mut Bot, text: &str| -> Vec<String> {
        b.send(Packet::new(c2s::COMMAND_SUGGESTION).varint(7).string(text));
        let d = b.wait(s2c::COMMAND_SUGGESTIONS).unwrap();
        let mut p = Reader::new(&d);
        (0..3).for_each(|_| drop(p.varint().unwrap()));
        let mut all: Vec<_> = (0..p.varint().unwrap()).map(|_| (p.string(1000).unwrap().to_string(), p.bool().unwrap()).0).collect();
        all.sort();
        all
    };
    assert_eq!(complete(&mut b, "/warp s"), ["sea", "set", "spawn"]);
    assert_eq!(complete(&mut b, "/warp shop "), ["Alice", "Bobby", "sea"]);
    asks(&mut b, "see Alice", "sees");
    asks(&mut a, "vanish", "hidden");
    b.wait(s2c::PLAYER_INFO_REMOVE).unwrap();
    asks(&mut b, "see Alice", "misses Alice");
    assert_eq!(complete(&mut b, "/warp shop "), ["Bobby", "sea"]);
    asks(&mut b, "warp set home", "set home");
    asks(&mut b, "warp shop", "off to shop");
    a.command("back");
    b.wait(s2c::PLAYER_INFO_UPDATE).unwrap();
    asks(&mut b, "see Alice", "sees");
}

#[test]
fn pets_boats_and_bars() {
    let script = r#"
command /pet:
	trigger:
		spawn a wolf at player
		set {_w} to last spawned entity
		if {_w} is a baby:
			send "wrong"
		tame {_w} for player
		make {_w} a baby
		if {_w} is a baby:
			if {_w} is tamed:
				send "pet of %owner of {_w}%"
		untame {_w}
		make {_w} an adult
		if {_w} isn't tamed:
			if {_w} is an adult:
				send "free, owner %owner of {_w}%"
command /boat:
	trigger:
		if player is riding a boat:
			send "wrong"
		spawn an oak chest boat at player
		make player ride last spawned entity
		wait 2 ticks
		send "vehicle %type of vehicle of player% %type of last spawned entity%"
		if player is riding a boat:
			if player is riding a chest boat:
				if player isn't riding a minecart:
					send "on a boat"
command /cart:
	trigger:
		spawn a chest minecart at player
		set {_c} to last spawned entity
		add 5 diamonds to inventory of {_c}
		remove 2 diamonds from {_c}'s inventory
		send "cart has %amount of diamonds in inventory of {_c}%"
		open inventory of {_c} to player
on inventory open:
	event-entity is a chest minecart
	send "opened %event-entity% with %amount of diamonds in event-inventory%" to player
command /target:
	trigger:
		spawn a zombie 5 blocks above player
		set target of last spawned entity to player
		send "wants %target of last spawned entity%"
		delete target of last spawned entity
		send "now %target of last spawned entity% burning"
		ignite last spawned entity
		if last spawned entity is burning:
			send "hot"
command /bar:
	trigger:
		create boss bar titled "Testbar"
		set {-bar} to last created boss bar
		add {-bar} to player
command /nobar:
	trigger:
		remove {-bar} from player
command /tags:
	trigger:
		send "%size of tag contents of item tag "swords"% swords"
"#;
    let (_f, _s, mut a) = play("pets", script);
    a.command("pet");
    says(&mut a, "pet of Alice");
    says(&mut a, "free, owner <none>");
    a.command("boat");
    says(&mut a, "vehicle oak chest boat");
    says(&mut a, "on a boat");
    a.command("cart");
    says(&mut a, "cart has 3");
    says(&mut a, "with 3");
    a.command("target");
    says(&mut a, "wants Alice");
    says(&mut a, "now <none> burning");
    says(&mut a, "hot");
    a.command("bar");
    packet(&mut a, s2c::BOSS_EVENT, "Testbar");
    a.command("nobar");
    a.wait(s2c::BOSS_EVENT).unwrap();
    asks(&mut a, "tags", "7 swords");
}

#[test]
fn example_scripts_run() {
    let f = Folder::new("examples", &[]);
    for e in std::fs::read_dir(repo().join("examples")).unwrap().flatten() {
        f.write(&e.file_name().to_string_lossy(), &std::fs::read_to_string(e.path()).unwrap());
    }
    let s = f.start(4);
    let mut a = Bot::join(s.addr, "Alice").unwrap();
    packet(&mut a, s2c::SET_OBJECTIVE, "My Server");
    asks(&mut a, "skript info", "ticks per second");
    asks(&mut a, "skript reload", "no mistakes");
    let mut b = Bot::join(s.addr, "Bob").unwrap();
    says(&mut a, "Bob is here for the first time! They are player number");
    // economy
    asks(&mut a, "balance", "Alice has $100");
    asks(&mut a, "pay Bob 30", "You paid $30");
    says(&mut b, "You got $30 from Alice");
    asks(&mut a, "pay Bob 1000", "You only have $70");
    asks(&mut a, "pay Bob 0", "more than 0");
    asks(&mut a, "eco give Bob 1.5", "Bob now has $131.5");
    a.command("top");
    says(&mut a, "1. Bob: $131.5");
    says(&mut a, "2. Alice: $70");
    // homes
    asks(&mut a, "home", "no home called home");
    asks(&mut a, "sethome", "Home home saved");
    asks(&mut a, "sethome two", "saved");
    asks(&mut a, "homes", "- two");
    asks(&mut a, "home", "Welcome home");
    asks(&mut a, "delhome two", "deleted");
    // shop
    a.command("shop");
    let w = window(&mut a);
    packet(&mut a, s2c::CONTAINER_SET_CONTENT, "Good pickaxe");
    click(&mut a, w, 16);
    says(&mut a, "This costs $100, you have $70");
    click(&mut a, w, 14);
    says(&mut a, "You bought");
    asks(&mut a, "bal", "Alice has $10");
    // moderation
    asks(&mut a, "mute Bob 10 minutes too loud", "can't write for 10 minutes: too loud");
    b.chat("hello?");
    says(&mut b, "You can't write for another");
    asks(&mut a, "unmute Bob", "can write again");
    b.chat("oh heck");
    says(&mut a, "Bob: oh ****");
    asks(&mut a, "warn Bob be nice", "1 of 3 warnings");
    packet(&mut b, s2c::SET_TITLE_TEXT, "Warning 1");
    asks(&mut a, "freeze Bob", "is frozen");
    // the rest
    asks(&mut a, "daily", "enjoy your present");
    asks(&mut a, "daily", "Come back in ");
    asks(&mut a, "seen Bob", "is online right now");
    asks(&mut a, "announce hello all", "hello all");
    a.command("wand");
    packet(&mut a, -1, "Magic wand");
    a.command("arena 1");
    packet(&mut a, s2c::BOSS_EVENT, "Wave 1 of 1");
    // whoever fights leaves: the arena is free again
    asks(&mut b, "arena", "There is already a fight");
    drop(a);
    says(&mut b, "Alice");
    b.command("arena 2");
    packet(&mut b, s2c::BOSS_EVENT, "Wave 1 of 2");
}
