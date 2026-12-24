//! Connects events of Gourd with the scripts. Only those that a script uses are listened to.
use crate::run::{C, Event, Run, guarded};
use crate::script::{Trigger, scripts};
use crate::server;
use crate::syntax::Source;
use crate::text::{from_game, out};
use crate::types;
use crate::value::{self, IntoVals, Inv, ItemValue, Vals, Value, player_name};
use gourd_plugin::{GameMode, Item, Listener, Location, Player, Pos, World, listen, overworld, players};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Default)]
struct Wiring {
    triggers: HashMap<Source, Rc<[Rc<Trigger>]>>,
    listeners: Vec<Listener>,
    /// For `every`: the tick at which it runs again.
    next: Vec<(Rc<Trigger>, u64)>,
    before: HashMap<Player, Before>,
    weather: Option<Rc<str>>,
    /// Ticks of the game's day and minute of the real day, for `at`.
    time: Option<(u64, i64)>,
}
/// What a player was like in the last tick.
#[derive(Clone)]
struct Before {
    place: Location,
    ground: bool,
    sprinting: bool,
    mode: GameMode,
    level: i32,
    food: i32,
}
impl Before {
    fn now(p: Player) -> Self {
        Self { place: p.location(), ground: p.on_ground(), sprinting: p.is_sprinting(), mode: p.gamemode(), level: p.level(), food: p.food() }
    }
}
thread_local!(static WIRING: RefCell<Wiring> = RefCell::default());

/// What an event knows, while scripts run.
pub struct Shot {
    vals: Vec<(&'static str, Vals)>,
    pub cancelled: bool,
}
impl Shot {
    pub fn new() -> Self {
        Self { vals: vec![], cancelled: false }
    }
    pub fn with(mut self, name: &'static str, v: impl IntoVals) -> Self {
        self.vals.push((name, v.vals()));
        self
    }
    pub fn get(&self, name: &str) -> Vals {
        self.vals.iter().find(|v| v.0 == name).map(|v| v.1.clone()).unwrap_or_default()
    }
    pub fn text(&self, name: &str) -> Option<String> {
        self.get(name).first().map(|v| out(&v.show()))
    }
    fn on(&self, name: &str) -> bool {
        !self.get(name).is_empty()
    }
    pub fn run(mut self, t: &Trigger) -> Self {
        let mut event = Event::new(t.def);
        event.vals = RefCell::new(std::mem::take(&mut self.vals));
        event.cancelled.set(self.cancelled);
        let event = Rc::new(event);
        guarded(|| {
            let mut run = Run::new(&t.code, event.clone());
            let fits = t.def.filter.as_ref().is_none_or(|f| f(&mut C { row: &t.def.row, call: &t.call, run: &mut run, all: true }));
            if fits {
                run.go();
            }
        });
        self.vals = event.vals.borrow().clone();
        self.cancelled = event.cancelled.get();
        self
    }
    /// Runs everything that waits for this.
    pub fn fire(mut self, s: Source) -> Self {
        for t in triggers(s).iter() {
            self = self.run(t);
        }
        self
    }
}
fn triggers(s: Source) -> Rc<[Rc<Trigger>]> {
    WIRING.with_borrow(|w| w.triggers.get(&s).cloned()).unwrap_or_else(|| Rc::new([]))
}
fn used(s: Source) -> bool {
    WIRING.with_borrow(|w| w.triggers.contains_key(&s))
}
/// Runs the triggers of only one script, for loading.
pub fn fire_in(script: &str, s: Source) {
    for t in triggers(s).iter().filter(|t| &*t.code.script == script) {
        Shot::new().run(t);
    }
}

/// Listens to what the scripts need now. `attackers`: some script asks who hit someone.
pub fn wire(attackers: bool) {
    let mut all: HashMap<Source, Vec<Rc<Trigger>>> = HashMap::new();
    for s in scripts() {
        for t in &s.triggers {
            all.entry(t.def.source).or_default().push(t.clone());
        }
    }
    let now = crate::run::tick();
    let old = WIRING.take();
    old.listeners.iter().for_each(|l| l.remove());
    // those that go on keep their time
    let next = all.get(&Source::Every).into_iter().flatten().map(|t| {
        let at = old.next.iter().find(|o| Rc::ptr_eq(&o.0, t)).map(|o| o.1);
        (t.clone(), at.unwrap_or_else(|| now + interval(t)))
    });
    let next = next.collect();
    let has = |s: Source| all.contains_key(&s);
    let mut l = vec![];
    if has(Source::Move) {
        l.push(listen(moved));
    }
    if has(Source::Click) {
        l.extend([listen(click_block), listen(click_air), listen(click_entity), listen(swing)]);
    }
    if has(Source::Click) || has(Source::HitBlock) {
        l.push(listen(hit_block));
    }
    if has(Source::Swing) {
        l.push(listen(|e: &mut gourd_plugin::SwingEvent| drop(Shot::new().with("player", e.player).with("item", e.item.clone()).fire(Source::Swing))));
    }
    if has(Source::Damage) || attackers {
        l.push(listen(damage));
    }
    if has(Source::Death) {
        l.push(listen(death));
    }
    if has(Source::Respawn) {
        l.push(listen(|e: &mut gourd_plugin::RespawnEvent| {
            let s = Shot::new().with("player", e.player).with("respawn location", e.location).fire(Source::Respawn);
            e.location = s.get("respawn location").first().and_then(Value::location);
        }));
    }
    macro_rules! simple {
        ($($s:ident $e:ident |$x:ident| $shot:expr;)*) => { $(if has(Source::$s) {
            l.push(listen(|$x: &mut gourd_plugin::$e| {
                if $shot.fire(Source::$s).cancelled {
                    $x.cancel();
                }
            }));
        })* };
    }
    simple! {
        Drop DropItemEvent |e| Shot::new().with("player", e.player).with("item", e.item.clone());
        Pickup PickupItemEvent |e| Shot::new().with("player", e.player).with("item", e.item.clone());
        Consume ConsumeEvent |e| Shot::new().with("player", e.player).with("item", e.item.clone());
        Spawn MobSpawnEvent |e| Shot::new().with("entity", e.entity);
        Flight ToggleFlightEvent |e| Shot::new().with("player", e.player).with("flying", e.flying);
        BlockPlace BlockPlaceEvent |e| Shot::new().with("player", e.player).with("block", block(&e.block));
        InventoryClick InventoryClickEvent |e| Shot::new()
            .with("player", e.player)
            .with("inventory", Value::Inv(Inv::Player(e.player)))
            .with("clicked slot number", e.slot)
            .with("item", e.item.clone())
            .with("click type", click_word(e.button == 1));
    }
    if has(Source::BlockBreak) {
        l.push(listen(|e: &mut gourd_plugin::BlockBreakEvent| {
            let s = Shot::new().with("player", e.player).with("block", block(&e.block)).fire(Source::BlockBreak);
            if s.cancelled {
                e.cancel();
            } else if s.on("no drops") {
                e.cancel();
                e.block.world().break_block(e.block.pos, false);
            }
        }));
    }
    if has(Source::Sneak) {
        l.push(listen(|e: &mut gourd_plugin::SneakEvent| drop(Shot::new().with("player", e.player).with("sneaking", e.sneaking).fire(Source::Sneak))));
    }
    if has(Source::Held) {
        l.push(listen(|e: &mut gourd_plugin::HotbarChangeEvent| {
            Shot::new().with("player", e.player).with("new slot", Value::Slot(Inv::Player(e.player), e.slot as usize)).with("item", e.item.clone()).fire(Source::Held);
        }));
    }
    if has(Source::Explode) {
        l.push(listen(|e: &mut gourd_plugin::ExplodeEvent| {
            let s = Shot::new().with("entity", e.source).with("explosion location", e.location).with("explosion power", e.power).fire(Source::Explode);
            if let Some(n) = s.get("explosion power").first().and_then(Value::num) {
                e.power = n.clamp(0.0, 50.0) as f32;
            }
            if s.cancelled {
                e.cancel();
            }
        }));
    }
    if has(Source::ProjectileHit) {
        l.push(listen(|e: &mut gourd_plugin::ProjectileHitEvent| {
            let at = e.location;
            let b = e.target.is_none().then(|| {
                // a little further, inside of the block
                let v = e.projectile.velocity();
                let len = v.length();
                let step = if len > 1e-6 { v * (0.1 / len) } else { Pos::new(0.0, -0.1, 0.0) };
                Value::Block(at.world, (at.pos + step).block(), None)
            });
            Shot::new().with("projectile", e.projectile).with("shooter", e.shooter).with("victim", e.target).with("hit location", at).with("hit block", b).fire(Source::ProjectileHit);
        }));
    }
    let triggers = all.into_iter().map(|(s, t)| (s, t.into())).collect();
    WIRING.set(Wiring { triggers, listeners: l, next, before: HashMap::new(), weather: old.weather, time: old.time });
}

fn block(b: &gourd_plugin::Block) -> Value {
    Value::Block(b.world(), b.pos, Some(b.full_name().into()))
}
fn click_word(right: bool) -> Value {
    Value::Word(types::CLICK, value::CLICKS[right as usize].into())
}
/// Names of Minecraft's damage types in the words of scripts.
pub fn cause_word(cause: &str) -> Value {
    let word = match cause {
        "player_attack" | "mob_attack" | "mob_attack_no_aggro" | "mace_smash" | "spear" | "sting" => "attack",
        "fall" | "fly_into_wall" | "ender_pearl" | "stalagmite" => "fall",
        "in_fire" | "campfire" | "hot_floor" => "fire",
        "on_fire" => "burn",
        "lava" | "sulfur_cube_hot" => "lava",
        "drown" | "dry_out" => "drowning",
        "in_wall" | "cramming" => "suffocation",
        "explosion" | "player_explosion" | "fireworks" | "bad_respawn_point" | "wind_charge" => "explosion",
        "out_of_world" | "outside_border" => "void",
        "arrow" | "trident" | "mob_projectile" | "thrown" | "fireball" | "unattributed_fireball" | "wither_skull" | "spit" => "projectile",
        "magic" | "indirect_magic" | "dragon_breath" => "magic",
        "wither" => "wither",
        "starve" => "starvation",
        "lightning_bolt" => "lightning",
        "cactus" | "sweet_berry_bush" => "contact",
        "thorns" => "thorns",
        "falling_block" | "falling_anvil" | "falling_stalactite" => "falling block",
        "freeze" => "freeze",
        "sonic_boom" => "sonic boom",
        _ => "unknown",
    };
    Value::Word(types::CAUSE, word.into())
}

fn moved(e: &mut gourd_plugin::MoveEvent) {
    let w = e.player.world();
    let (from, to) = (w.at(e.from), w.at(e.to));
    // a bit below the feet: that is the block someone stands on, also for slabs
    let under = |p: Pos| Pos::new(p.x, p.y - 0.2, p.z).block();
    let mut s = Shot::new().with("player", e.player).with("past location", from).with("new location", to).with("block", Value::Block(w, under(e.to), None));
    if under(e.from) != under(e.to) {
        s = s.with("new block", true);
    }
    if e.from == e.to {
        s = s.with("turned", true);
    }
    if s.fire(Source::Move).cancelled {
        e.cancel();
    }
}
fn click(p: Player, left: bool, item: &Item) -> Shot {
    let s = Shot::new().with("player", p).with("item", item.clone()).with("click type", click_word(!left));
    if left { s.with("left", true) } else { s }
}
fn click_block(e: &mut gourd_plugin::ClickBlockEvent) {
    if click(e.player, false, &e.item).with("block", block(&e.block)).fire(Source::Click).cancelled {
        e.cancel();
    }
}
fn click_air(e: &mut gourd_plugin::UseItemEvent) {
    if click(e.player, false, &e.item).fire(Source::Click).cancelled {
        e.cancel();
    }
}
fn click_entity(e: &mut gourd_plugin::ClickEntityEvent) {
    if click(e.player, false, &e.item).with("entity", e.entity).fire(Source::Click).cancelled {
        e.cancel();
    }
}
fn swing(e: &mut gourd_plugin::SwingEvent) {
    // blocks have their own event, and hitting a mob is an attack
    if e.player.look(4.5, true).is_none() {
        click(e.player, true, &e.item).fire(Source::Click);
    }
}
fn hit_block(e: &mut gourd_plugin::HitBlockEvent) {
    let mut cancelled = click(e.player, true, &e.item).with("block", block(&e.block)).fire(Source::Click).cancelled;
    cancelled |= Shot::new().with("player", e.player).with("item", e.item.clone()).with("block", block(&e.block)).fire(Source::HitBlock).cancelled;
    if cancelled {
        e.cancel();
    }
}
fn damage(e: &mut gourd_plugin::DamageEvent) {
    if let Some(a) = e.attacker {
        server::hit(e.target, a);
    }
    if !used(Source::Damage) {
        return;
    }
    let s = Shot::new().with("victim", e.target).with("attacker", e.attacker).with("damage", e.amount / 2.0).with("damage cause", cause_word(&e.cause())).fire(Source::Damage);
    if let Some(n) = s.get("damage").first().and_then(Value::num).filter(|n| n.is_finite()) {
        e.amount = (n.clamp(0.0, 1e6) * 2.0) as f32;
    }
    if s.cancelled {
        e.cancel();
    }
}
fn death(e: &mut gourd_plugin::DeathEvent) {
    let old = e.message().map(|m| from_game(&m));
    let s = Shot::new().with("victim", e.entity).with("attacker", e.killer).with("damage cause", cause_word(&e.cause())).with("death message", old.clone()).fire(Source::Death);
    let new = s.get("death message").first().map(|v| v.show().to_string());
    if new != old {
        e.set_message(new.map(|n| out(&n)));
    }
    if s.on("keep") {
        e.keep_inventory();
    } else if s.on("no drops") {
        e.no_drops();
    }
}

pub fn joined(e: &mut gourd_plugin::JoinEvent) {
    server::joined(e.player);
    let old = e.message.as_ref().map(|m| from_game(m));
    let mut s = Shot::new().with("player", e.player).with("join message", old.clone());
    if server::is_new(e.player) {
        s = s.fire(Source::FirstJoin);
    }
    s = s.fire(Source::Join);
    if s.get("join message").first().map(|v| v.show().to_string()) != old {
        e.message = s.text("join message");
    }
}
pub fn quit(e: &mut gourd_plugin::QuitEvent) {
    let old = e.message.as_ref().map(|m| from_game(m));
    let s = Shot::new().with("player", e.player).with("quit message", old.clone()).fire(Source::Quit);
    if s.get("quit message").first().map(|v| v.show().to_string()) != old {
        e.message = s.text("quit message");
    }
    WIRING.with_borrow_mut(|w| w.before.remove(&e.player));
    server::left(e.player);
}
pub fn chat(e: &mut gourd_plugin::ChatEvent) {
    let p = e.player;
    let name = server::chat_name(p);
    if !used(Source::Chat) {
        if let Some(n) = name {
            e.format = Some(format!("<{}> {{message}}", out(&n)));
        }
        return;
    }
    let old: Rc<str> = e.message.as_str().into();
    let everyone = players();
    let s = Shot::new().with("player", p).with("message", old.clone()).with("recipients", everyone.clone());
    let s = s.fire(Source::Chat);
    if s.cancelled {
        return e.cancel();
    }
    let new = s.get("message").first().map_or_else(|| "".into(), |v| v.show());
    let look = match (s.text("chat format"), &name) {
        (Some(f), _) => Some(f),
        (None, Some(n)) => Some(format!("<{}> {{message}}", out(n))),
        // colours that a script wrote
        (None, None) if new != old => Some(format!("<{}> {{message}}", player_name(p))),
        _ => None,
    };
    let to: Vec<Player> = s.get("recipients").iter().filter_map(|v| if let Value::Player(p) = v { Some(*p) } else { None }).collect();
    let line = look.map(|l| {
        let shown = out(&name.unwrap_or_else(|| player_name(p).to_string()));
        l.replace("{player}", &shown).replace("%1$s", &shown).replace("%2$s", "{message}").replace("{message}", &out(&new))
    });
    if to.len() != everyone.len() {
        e.cancel();
        let line = line.unwrap_or_else(|| format!("<{}> {}", player_name(p), out(&new)));
        to.iter().for_each(|t| t.message(&line));
        return crate::host::info(&crate::text::uncolored(&from_game(&line)));
    }
    if line.is_some() {
        // the whole line is in the format, so that the server changes nothing in it
        e.format = line;
    }
}
pub fn command(e: &mut gourd_plugin::CommandEvent) {
    if !used(Source::Command) {
        return;
    }
    let (label, args) = e.command.split_once(' ').unwrap_or((&e.command, ""));
    let s = Shot::new().with("player", e.player).with("command", label).with("full command", e.command.as_str());
    let s = if args.is_empty() { s } else { s.with("arguments", args) };
    if s.fire(Source::Command).cancelled {
        e.cancel();
    }
}

pub fn menu_clicked(p: Player, inv: Inv, slot: usize, item: Item, right: bool) {
    let s = Shot::new().with("player", p).with("inventory", Value::Inv(inv.clone())).with("slot", Value::Slot(inv, slot)).with("clicked slot number", slot);
    s.with("item", Value::from(ItemValue::new(item))).with("click type", click_word(right)).fire(Source::InventoryClick);
}
pub fn menu_moved(p: Player, inv: Inv, open: bool) {
    let s = if open { Source::InventoryOpen } else { Source::InventoryClose };
    if used(s) {
        Shot::new().with("player", p).with("inventory", Value::Inv(inv)).fire(s);
    }
}

fn interval(t: &Trigger) -> u64 {
    let event = Rc::new(Event::new(t.def));
    let mut run = Run::new(&t.code, event);
    let span = t.call.args.first().cloned().flatten().and_then(|e| run.one(&e));
    if let Some(Value::Span(ms)) = span { (ms as u64 / 50).max(1) } else { 20 }
}
/// The worlds after `in`, or nothing if it runs once.
fn worlds(t: &Trigger) -> Vec<World> {
    let mut run = Run::new(&t.code, Rc::new(Event::new(t.def)));
    let mut c = C { row: &t.def.row, call: &t.call, run: &mut run, all: true };
    c.vals(1).iter().filter_map(|v| if let Value::World(w) = v { Some(*w) } else { None }).collect()
}
fn run_timed(t: &Trigger) {
    match worlds(t) {
        w if w.is_empty() => drop(Shot::new().with("world", overworld()).run(t)),
        w => w.into_iter().for_each(|w| drop(Shot::new().with("world", w).run(t))),
    }
}

/// Everything that has to be looked at every tick.
pub fn tick() {
    let now = crate::run::tick();
    let due: Vec<Rc<Trigger>> = WIRING.with_borrow_mut(|w| w.next.iter_mut().filter(|n| n.1 <= now).map(|n| {
        n.1 = u64::MAX;
        n.0.clone()
    }).collect());
    for t in due {
        let next = now + interval(&t);
        WIRING.with_borrow_mut(|w| w.next.iter_mut().filter(|n| Rc::ptr_eq(&n.0, &t)).for_each(|n| n.1 = next));
        run_timed(&t);
    }
    if used(Source::At) {
        at_times();
    }
    if used(Source::Weather) && now % 10 == 0 {
        let new = server::weather();
        let old = WIRING.with_borrow_mut(|w| w.weather.replace(new.clone()));
        if old.is_some_and(|o| o != new) {
            Shot::new().with("new weather", Value::Word(types::WEATHER, new)).with("world", overworld()).fire(Source::Weather);
        }
    }
    const WATCHED: [Source; 7] = [Source::Sprint, Source::GameMode, Source::Level, Source::Food, Source::WorldChange, Source::Jump, Source::Teleport];
    if WATCHED.into_iter().any(used) {
        players().into_iter().for_each(watch);
    }
}
fn at_times() {
    let time = gourd_plugin::time_of_day();
    let minute = {
        let (_, _, _, h, m, _, _) = value::date_parts(crate::host::unix_ms());
        (h * 60 + m) as i64
    };
    let Some((old, old_minute)) = WIRING.with_borrow_mut(|w| w.time.replace((time, minute))) else { return };
    for t in triggers(Source::At).iter() {
        let mut run = Run::new(&t.code, Rc::new(Event::new(t.def)));
        let Some(Value::Time(at)) = t.call.args.first().cloned().flatten().and_then(|e| run.one(&e)) else { continue };
        let now = if t.call.pattern == 0 {
            minute != old_minute && minute == ((at as i64 + 6000) * 60 / 1000).rem_euclid(1440)
        } else {
            // a jump of the time, such as by /time set, counts only if it goes less than half a day ahead
            let passed = time.wrapping_sub(old);
            let until = (at as u64 + 24000 - old % 24000) % 24000;
            passed > 0 && passed < 12000 && (if until == 0 { 24000 } else { until }) <= passed
        };
        if now {
            run_timed(t);
        }
    }
}
fn watch(p: Player) {
    let new = Before::now(p);
    let Some(old) = WIRING.with_borrow_mut(|w| w.before.insert(p, new.clone())) else { return };
    let s = || Shot::new().with("player", p);
    if old.sprinting != new.sprinting {
        s().with("sprinting", new.sprinting).fire(Source::Sprint);
    }
    if old.mode != new.mode {
        s().with("gamemode", new.mode).with("past gamemode", old.mode).fire(Source::GameMode);
    }
    if old.level != new.level {
        s().with("new level", new.level).with("old level", old.level).fire(Source::Level);
    }
    if old.food != new.food {
        s().with("new food level", new.food as f64 / 2.0).with("old food level", old.food as f64 / 2.0).fire(Source::Food).cancelled.then(|| {
            p.set_food(old.food);
            WIRING.with_borrow_mut(|w| w.before.get_mut(&p).map(|b| b.food = old.food));
        });
    }
    let changed = old.place.world != new.place.world;
    if changed {
        s().with("past world", old.place.world).with("new world", new.place.world).fire(Source::WorldChange);
    }
    let step = old.place.pos.distance(new.place.pos);
    if changed || step > 8.0 {
        s().with("past location", old.place).with("new location", new.place).fire(Source::Teleport);
    } else if old.ground && !new.ground && new.place.pos.y - old.place.pos.y > 0.2 && !p.is_flying() {
        s().fire(Source::Jump);
    }
}
