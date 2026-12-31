//! What scripts need from the server beyond the plain API: players by name, permissions, bans, experience and so on.
use crate::run::{VARS, complain};
use crate::state;
use crate::text::{out, uncolored};
use crate::value::{self, Inv, ItemValue, MenuData, Value, player_name};
use gourd_plugin::{BossBar, Click, Entity, Item, Location, Player, players};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

pub const VERSION: &str = "26.4.1";

/// When someone was here.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Visits {
    first: i64,
    last: i64,
    name: String,
    #[serde(default)]
    id: String,
}

thread_local! {
    /// Title and progress of the boss bars.
    pub static BARS: RefCell<HashMap<String, (Rc<str>, f64)>> = RefCell::default();
    static OWN_BARS: RefCell<Vec<BossBar>> = const { RefCell::new(vec![]) };
    static NEW: RefCell<HashSet<Player>> = RefCell::default();
    static NICKS: RefCell<HashMap<Player, Rc<str>>> = RefCell::default();
    static ATTACKERS: RefCell<HashMap<Entity, Entity>> = RefCell::default();
    /// What nothing can hurt.
    static SAFE: RefCell<HashSet<Entity>> = RefCell::default();
    /// Where players were, and when they did something last.
    static AWAY: RefCell<HashMap<Player, (Location, u64)>> = RefCell::default();
    /// Some script asks for that.
    pub static WATCH_IDLE: Cell<bool> = const { Cell::new(false) };
    /// Names with the time at which their ban ends.
    static BANS: RefCell<Option<BTreeMap<String, i64>>> = const { RefCell::new(None) };
    static TIMES: RefCell<std::collections::VecDeque<u64>> = RefCell::default();
    pub static MAX_PLAYERS: Cell<u32> = const { Cell::new(20) };
}

/// Someone online: the exact name, or the start of it.
pub fn find_player(name: &str) -> Option<Player> {
    if name.is_empty() {
        return None;
    }
    if let Some(p) = gourd_plugin::find_player(name) {
        return Some(p);
    }
    let low = name.to_lowercase();
    players().into_iter().find(|p| player_name(*p).to_lowercase().starts_with(&low))
}
pub fn may(p: Player, permission: &str) -> bool {
    permission.is_empty() || p.has_permission(permission)
}
pub fn is_player_name(n: &str) -> bool {
    (1..=32).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
}
/// Something in a script doesn't exist in the game. Says it a few times.
pub fn unknown(what: &str, name: &str) {
    complain(format!("there is no {what} \"{name}\""));
}
pub fn max_players() -> u32 {
    MAX_PLAYERS.get()
}

pub fn joined(p: Player) {
    let name = p.name();
    value::remember_name(p, &name);
    let now = crate::host::unix_ms();
    let old: Option<Visits> = p.load("visits");
    if old.is_none() {
        NEW.with_borrow_mut(|n| n.insert(p));
    }
    p.save("visits", &Visits { first: old.map_or(now, |v| v.first), last: now, name, id: value::entity_uuid(p.into()) });
}
pub fn left(p: Player) {
    NEW.with_borrow_mut(|n| n.remove(&p));
    NICKS.with_borrow_mut(|n| n.remove(&p));
    state::forget(p);
    set_invulnerable(p.into(), false);
    AWAY.with_borrow_mut(|a| a.remove(&p));
}
pub fn is_new(p: Player) -> bool {
    NEW.with_borrow(|n| n.contains(&p))
}
pub fn played_before(p: Player) -> bool {
    !is_new(p) && login(p, true).is_some()
}
pub fn login(p: Player, first: bool) -> Option<Value> {
    let v: Visits = p.load("visits")?;
    Some(Value::Date(if first { v.first } else { v.last }))
}
/// Names of everyone who was here before.
pub fn load_names() {
    for (name, v) in gourd_plugin::load_all_players::<Visits>("visits") {
        if let Some(p) = value::player_from_uuid(&v.id) {
            value::remember_name(p, &name);
        }
    }
}

/// The name for chat, as text of a script.
pub fn shown_name(p: Player) -> String {
    NICKS.with_borrow(|n| n.get(&p).cloned()).unwrap_or_else(|| player_name(p)).to_string()
}
pub fn set_shown_name(p: Player, name: Option<Rc<str>>) {
    match &name {
        Some(n) => drop(NICKS.with_borrow_mut(|x| x.insert(p, n.clone()))),
        None => drop(NICKS.with_borrow_mut(|x| x.remove(&p))),
    }
    // a name for the tab list alone counts more
    if state::tab_name(p).is_none() {
        p.set_tab_name(name.map_or_else(|| player_name(p).to_string(), |n| out(&n)));
    }
}
/// How a line in chat looks, if a script changed the name.
pub fn chat_name(p: Player) -> Option<String> {
    let (prefix, suffix) = (state::affix(p, false), state::affix(p, true));
    let nick = NICKS.with_borrow(|n| n.get(&p).cloned());
    if prefix.is_none() && suffix.is_none() && nick.is_none() {
        return None;
    }
    Some(format!("{}{}{}", prefix.unwrap_or_else(|| "".into()), shown_name(p), suffix.unwrap_or_else(|| "".into())))
}

pub fn own_bar(b: BossBar) {
    OWN_BARS.with_borrow_mut(|all| {
        if all.len() >= 200 {
            let old = all.remove(0);
            old.remove();
            BARS.with_borrow_mut(|b| b.remove(&format!("{old:?}")));
        }
        all.push(b);
    });
}

pub fn hit(target: Entity, attacker: Entity) {
    ATTACKERS.with_borrow_mut(|a| {
        if a.len() > 5000 {
            a.clear();
        }
        a.insert(target, attacker);
    });
}
pub fn last_attacker(e: Entity) -> Option<Entity> {
    ATTACKERS.with_borrow(|a| a.get(&e).copied())
}

// ---- god mode, and who is away ----

/// Nothing hurts it any more. Gourd can't do it by itself, so its damage is cancelled.
pub fn set_invulnerable(e: Entity, on: bool) {
    SAFE.with_borrow_mut(|s| {
        if s.len() > 1000 {
            s.retain(Entity::exists);
        }
        if on { s.insert(e) } else { s.remove(&e) }
    });
}
pub fn is_invulnerable(e: Entity) -> bool {
    SAFE.with_borrow(|s| s.contains(&e))
}
/// Someone wrote something.
pub fn active(p: Player) {
    AWAY.with_borrow_mut(|a| {
        if let Some(a) = a.get_mut(&p) {
            a.1 = crate::host::clock();
        }
    });
}
/// Looks who moved, once a second. Does nothing until a script needs it.
pub fn watch_idle() {
    if !WATCH_IDLE.get() {
        return;
    }
    let now = crate::host::clock();
    for p in gourd_plugin::players() {
        let l = p.location();
        AWAY.with_borrow_mut(|a| match a.get_mut(&p) {
            Some(old) if old.0 == l => {}
            Some(old) => *old = (l, now),
            None => drop(a.insert(p, (l, now))),
        });
    }
}
/// Milliseconds.
pub fn idle(p: Player) -> i64 {
    AWAY.with_borrow(|a| a.get(&p).map_or(0, |a| crate::host::clock().saturating_sub(a.1) as i64))
}

// ---- experience: levels and a bar are kept, scripts want points ----

fn level_size(level: f64) -> f64 {
    if level < 15.0 { 2.0 * level + 7.0 } else if level < 30.0 { 5.0 * level - 38.0 } else { 9.0 * level - 158.0 }
}
fn points_at(l: f64) -> f64 {
    if l <= 16.0 { l * l + 6.0 * l } else if l <= 31.0 { 2.5 * l * l - 40.5 * l + 360.0 } else { 4.5 * l * l - 162.5 * l + 2220.0 }
}
pub fn experience(p: Player) -> f64 {
    let l = p.level() as f64;
    (points_at(l) + p.xp_progress() as f64 * level_size(l)).round()
}
/// Level and progress for a number of points.
pub fn split_experience(points: f64) -> (i32, f32) {
    let points = if points.is_finite() { points.clamp(0.0, 2e9) } else { 0.0 };
    let (mut low, mut high) = (0i32, 25_000i32);
    while low < high {
        let mid = (low + high + 1) / 2;
        if points_at(mid as f64) <= points { low = mid } else { high = mid - 1 }
    }
    (low, ((points - points_at(low as f64)) / level_size(low as f64)).clamp(0.0, 0.9999) as f32)
}
pub fn set_experience(p: Player, points: f64) {
    let (level, progress) = split_experience(points);
    p.set_level(level);
    p.set_xp_progress(progress);
}

fn money_name(p: Player) -> String {
    format!("money::{}", Value::Player(p).key().to_lowercase())
}
pub fn money(p: Player) -> f64 {
    let name = money_name(p);
    VARS.with_borrow(|v| v.get(&name).and_then(Value::num)).or_else(|| crate::script::default_variable(&name)?.num()).unwrap_or(0.0)
}
pub fn set_money(p: Player, n: f64) {
    VARS.with_borrow_mut(|v| v.set(&money_name(p), Some(n.into())));
}

// ---- bans with an end ----

fn bans<R>(f: impl FnOnce(&mut BTreeMap<String, i64>) -> R) -> R {
    BANS.with_borrow_mut(|b| f(b.get_or_insert_with(|| gourd_plugin::load("bans").unwrap_or_default())))
}
/// The ban of this name ends after some milliseconds, or never.
pub fn ban_until(name: &str, time: Option<i64>) {
    let name = name.to_lowercase();
    bans(|b| {
        match time {
            Some(t) => drop(b.insert(name, crate::host::unix_ms().saturating_add(t))),
            None if b.remove(&name).is_none() => return,
            None => {}
        }
        gourd_plugin::save("bans", b);
    });
}
pub fn is_banned(name: &str) -> bool {
    bans(|b| b.contains_key(&name.to_lowercase()))
}
pub fn end_bans() {
    let now = crate::host::unix_ms();
    let over: Vec<String> = bans(|b| b.iter().filter(|b| *b.1 <= now).map(|b| b.0.clone()).collect());
    for name in over {
        gourd_plugin::run_command(format!("pardon {name}"));
        ban_until(&name, None);
    }
}

// ---- server ----

pub fn weather() -> Rc<str> {
    gourd_plugin::weather().as_str().into()
}
pub fn set_weather(w: &str) {
    gourd_plugin::set_weather(w);
}
pub fn count_tick() {
    TIMES.with_borrow_mut(|t| {
        t.push_back(crate::host::clock());
        if t.len() > 101 {
            t.pop_front();
        }
    });
}
pub use gourd_plugin::performance;
pub fn tps() -> f64 {
    TIMES.with_borrow(|t| match (t.front(), t.back()) {
        (Some(a), Some(b)) if b > a => ((t.len() - 1) as f64 * 1000.0 / (b - a) as f64).min(20.0),
        _ => 20.0,
    })
}
/// Adds a line to a file in `logs/`.
pub fn log_to(file: &str, text: &str) {
    let file: String = file.trim_end_matches(".log").chars().map(|c| if c.is_alphanumeric() || " _-".contains(c) { c } else { '_' }).take(60).collect();
    if file.trim().is_empty() {
        return;
    }
    let time = value::format_date(crate::host::unix_ms(), "yyyy-MM-dd HH:mm:ss");
    if let Err(e) = gourd_plugin::append_file(&format!("logs/{}.log", file.trim()), format!("[{time}] {}\n", uncolored(text))) {
        complain(format!("can't write to the log {file:?}: {}", e.message()));
    }
}

/// Number of the item component with a player's skin.
pub const PROFILE: u16 = 73;
/// The head of a player. Clients look up the skin by name themselves.
pub fn head(v: &Value) -> Option<ItemValue> {
    let name = match v {
        Value::Player(p) => player_name(*p),
        v => v.show(),
    };
    if !is_player_name(&name) || name.len() > 16 {
        return None;
    }
    // not a complete profile: a name, no id, no properties, and no skin of our own
    let mut data = vec![0, 1, name.len() as u8];
    data.extend(name.bytes());
    data.extend([0, 0, 0, 0, 0, 0]);
    let mut item = ItemValue::of("player_head");
    let mut json = serde_json::to_value(&item.item).ok()?;
    json["other"] = serde_json::json!([[PROFILE, data]]);
    item.item = serde_json::from_value::<Item>(json).ok()?;
    Some(item)
}

// ---- menus ----

pub fn menu_click(m: &Rc<MenuData>, c: &mut Click) {
    let item = m.items.borrow().get(c.slot).cloned().unwrap_or_else(Item::empty);
    crate::events::menu_clicked(c.player, Inv::Menu(m.clone()), c.slot, item, c.right);
}
pub fn menu_closed(m: &Rc<MenuData>, p: Player) {
    crate::events::menu_moved(p, Inv::Menu(m.clone()), false);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn experience_points() {
        assert_eq!(split_experience(0.0), (0, 0.0));
        assert_eq!(split_experience(7.0).0, 1);
        assert_eq!(split_experience(1395.0).0, 30);
        assert!((split_experience(10.0).1 - 3.0 / 9.0).abs() < 1e-6);
        assert_eq!(split_experience(f64::NAN).0, 0);
        assert!(split_experience(1e300).0 > 20_000);
    }
    #[test]
    fn number_of_the_profile() {
        assert_eq!(gourd_data::id_of("data_component_type", "profile"), Some(PROFILE));
        assert!(is_player_name("Notch_1") && !is_player_name("a b") && !is_player_name("@a"));
    }
}
