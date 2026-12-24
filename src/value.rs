//! What variables, arguments and so on can hold.
use crate::names;
use crate::text;
use crate::types::{self, Ty};
use gourd_plugin::{BlockPos, BossBar, Container, Entity, GameMode, Item, Location, NameKind, Player, Pos, World};
use serde_json::{Value as Json, json};
use smallvec::{SmallVec, smallvec};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub enum Value {
    Num(f64),
    Bool(bool),
    Text(Rc<str>),
    Player(Player),
    Entity(Entity),
    /// The last part is what it is said to be, for blocks that aren't there yet or any more.
    Block(World, BlockPos, Option<Rc<str>>),
    Loc(Location),
    World(World),
    Item(Rc<ItemValue>),
    Vector(Pos),
    /// Milliseconds.
    Span(i64),
    /// Milliseconds since 1970.
    Date(i64),
    /// Ticks of the Minecraft day, 0 is 6:00.
    Time(i32),
    Mode(GameMode),
    Color(u32),
    /// A type of entity.
    Kind(Rc<str>),
    /// Name and level; 0 if none was given.
    Ench(Rc<str>, i32),
    Effect(Rc<str>),
    Inv(Inv),
    Slot(Inv, usize),
    Bar(BossBar),
    Console,
    Dir(Rc<[Step]>),
    /// A list that gives each value only once.
    Queue(Rc<[Value]>),
    /// Name of a function.
    Function(Rc<str>),
    /// A word with a type: a damage cause, kind of weather, biome, click, sound, particle, script or tag.
    Word(Ty, Rc<str>),
}
pub type Vals = SmallVec<[Value; 1]>;

#[derive(Clone, Debug, PartialEq)]
pub struct ItemValue {
    /// All ids it can be, for groups such as `any sword`. The item has the first.
    pub kinds: Rc<[Rc<str>]>,
    pub item: Item,
}
/// Something with slots.
#[derive(Clone, Debug)]
pub enum Inv {
    Player(Player),
    Menu(Rc<MenuData>),
    /// A chest or something else in the world, or an ender chest.
    World(Container),
}
#[derive(Debug)]
pub struct MenuData {
    pub title: RefCell<Rc<str>>,
    pub items: RefCell<Vec<Item>>,
    pub viewers: RefCell<Vec<Player>>,
}
/// A part of a direction, in blocks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// The same for everyone: x, y, z.
    World(f64, f64, f64),
    /// Depends on where someone looks: forward, right, stay level.
    Look(f64, f64, bool),
}

thread_local! {
    /// Names of players, also those that aren't here.
    static PLAYER_NAMES: RefCell<HashMap<Player, Rc<str>>> = RefCell::default();
}
pub fn remember_name(p: Player, name: &str) {
    PLAYER_NAMES.with_borrow_mut(|n| n.insert(p, name.into()));
}
pub fn player_name(p: Player) -> Rc<str> {
    PLAYER_NAMES.with_borrow(|n| n.get(&p).cloned()).unwrap_or_else(|| {
        let name = p.name();
        if !name.is_empty() {
            remember_name(p, &name);
        }
        name.into()
    })
}
/// Someone who was here before, by name.
pub fn known_player(name: &str) -> Option<Player> {
    if name.len() >= 32 {
        return player_from_uuid(name);
    }
    PLAYER_NAMES.with_borrow(|n| n.iter().find(|n| n.1.eq_ignore_ascii_case(name)).map(|n| *n.0))
}
/// Everyone who was here before.
pub fn known_players() -> Vec<Player> {
    PLAYER_NAMES.with_borrow(|n| n.keys().copied().collect())
}
/// The unique id with dashes.
pub fn uuid_text(id: &str) -> String {
    let id: String = id.chars().filter(|c| *c != '-').collect();
    if id.len() != 32 || !id.is_ascii() {
        return id;
    }
    format!("{}-{}-{}-{}-{}", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..])
}
pub fn entity_uuid(e: Entity) -> String {
    uuid_text(serde_json::to_value(e).ok().as_ref().and_then(Json::as_str).unwrap_or_default())
}
pub fn entity_from_uuid(id: &str) -> Option<Entity> {
    let id: String = id.chars().filter(|c| *c != '-').collect();
    (id.len() == 32).then(|| serde_json::from_value(Json::String(id)).ok()).flatten()
}
pub fn player_from_uuid(id: &str) -> Option<Player> {
    let id: String = id.chars().filter(|c| *c != '-').collect();
    (id.len() == 32).then(|| serde_json::from_value(Json::String(id)).ok()).flatten()
}

/// Makes an item without asking the server, also for blocks that aren't items.
pub fn raw_item(id: &str, count: i32) -> Item {
    let mut v = serde_json::to_value(Item::empty()).unwrap_or_default();
    v["id"] = id.into();
    v["count"] = count.into();
    serde_json::from_value(v).unwrap_or_else(|_| Item::empty())
}
impl ItemValue {
    pub fn new(item: Item) -> Self {
        let id = if item.is_empty() { "air" } else { item.kind() };
        Self { kinds: Rc::new([id.into()]), item }
    }
    pub fn of(id: &str) -> Self {
        Self { kinds: Rc::new([id.into()]), item: raw_item(id, 1) }
    }
    pub fn id(&self) -> &str {
        &self.kinds[0]
    }
    /// One of the kinds it can be.
    pub fn pick(&self) -> Item {
        if self.kinds.len() == 1 || self.item.kind() != &*self.kinds[0] {
            return self.item.clone();
        }
        let real: Vec<_> = self.kinds.iter().filter(|k| names::exists(NameKind::Item, k)).collect();
        if real.is_empty() {
            return self.item.clone();
        }
        let kind = real[crate::host::random(0, real.len() as i64 - 1) as usize];
        let mut v = serde_json::to_value(&self.item).unwrap_or_default();
        v["id"] = kind.to_string().into();
        serde_json::from_value(v).unwrap_or_else(|_| self.item.clone())
    }
    /// Does an item fit this description?
    pub fn matches(&self, i: &Item) -> bool {
        let id = if i.is_empty() { "air" } else { i.kind() };
        self.kinds.iter().any(|k| &**k == id)
            && (self.item.custom_name().is_none() || self.item.custom_name() == i.custom_name())
            && (self.item.lore_lines().is_empty() || self.item.lore_lines() == i.lore_lines())
            && self.enchantments().iter().all(|(n, l)| {
                let has = enchantments(i).into_iter().find(|e| e.0 == *n).map_or(0, |e| e.1);
                has >= (*l).max(1)
            })
    }
    pub fn enchantments(&self) -> Vec<(Rc<str>, i32)> {
        enchantments(&self.item)
    }
}
pub fn enchantments(i: &Item) -> Vec<(Rc<str>, i32)> {
    let v = serde_json::to_value(i).unwrap_or_default();
    let list = v["enchantments"].as_array().cloned().unwrap_or_default();
    list.iter().filter_map(|e| Some((e[0].as_str()?.into(), e[1].as_i64()? as i32))).collect()
}

macro_rules! from {
    ($($t:ty => |$v:ident| $e:expr;)*) => { $(impl From<$t> for Value { fn from($v: $t) -> Value { $e } })* };
}
from! {
    f64 => |v| Value::Num(v);
    f32 => |v| Value::Num(v as f64);
    i32 => |v| Value::Num(v as f64);
    i64 => |v| Value::Num(v as f64);
    u8 => |v| Value::Num(v as f64);
    usize => |v| Value::Num(v as f64);
    bool => |v| Value::Bool(v);
    &str => |v| Value::Text(v.into());
    String => |v| Value::Text(v.into());
    Rc<str> => |v| Value::Text(v);
    Player => |v| Value::Player(v);
    Entity => |v| match v.as_player() { Some(p) => Value::Player(p), None => Value::Entity(v) };
    Location => |v| Value::Loc(v);
    World => |v| Value::World(v);
    Item => |v| Value::Item(Rc::new(ItemValue::new(v)));
    ItemValue => |v| Value::Item(Rc::new(v));
    GameMode => |v| Value::Mode(v);
    Pos => |v| Value::Vector(v);
    gourd_plugin::Block => |v| Value::Block(v.world(), v.pos, None);
}

/// Something a table row can answer with.
pub trait IntoVals {
    fn vals(self) -> Vals;
}
impl<T: Into<Value>> IntoVals for T {
    fn vals(self) -> Vals {
        smallvec![self.into()]
    }
}
impl<T: Into<Value>> IntoVals for Option<T> {
    fn vals(self) -> Vals {
        self.map(Into::into).into_iter().collect()
    }
}
impl<T: Into<Value>> IntoVals for Vec<T> {
    fn vals(self) -> Vals {
        self.into_iter().map(Into::into).collect()
    }
}
impl IntoVals for Option<Vals> {
    fn vals(self) -> Vals {
        self.unwrap_or_default()
    }
}
impl IntoVals for Vals {
    fn vals(self) -> Vals {
        self
    }
}

pub const MODES: [(&str, GameMode); 4] = [
    ("survival", GameMode::Survival),
    ("creative", GameMode::Creative),
    ("adventure", GameMode::Adventure),
    ("spectator", GameMode::Spectator),
];
pub const CAUSES: &[&str] = &[
    "attack", "fall", "fire", "burn", "lava", "drowning", "suffocation", "explosion", "void", "projectile", "magic", "poison", "wither", "starvation",
    "lightning", "contact", "thorns", "falling block", "freeze", "sonic boom", "unknown",
];
pub const CLICKS: &[&str] = &["left mouse button", "right mouse button", "shift+left mouse button", "shift+right mouse button", "drop key", "number key", "creative action"];

pub fn number(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "infinity" } else { "-infinity" }.into();
    }
    let s = format!("{:.2}", if v.abs() < 1e15 { (v * 100.0 + v.signum() * 1e-7).round() / 100.0 } else { v });
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}
const UNITS: [(&str, i64); 7] = [
    ("year", 365 * 86_400_000),
    ("month", 30 * 86_400_000),
    ("week", 7 * 86_400_000),
    ("day", 86_400_000),
    ("hour", 3_600_000),
    ("minute", 60_000),
    ("second", 1000),
];
pub fn span_text(ms: i64) -> String {
    let mut parts: Vec<String> = vec![];
    let mut left = ms.abs();
    for (unit, len) in UNITS {
        let n = if unit == "second" { left as f64 / 1000.0 } else { (left / len) as f64 };
        left %= len;
        if n > 0.0 {
            parts.push(format!("{} {unit}{}", number(n), if n == 1.0 { "" } else { "s" }));
        }
    }
    match &parts[..] {
        [] => "0 seconds".into(),
        [one] => one.clone(),
        // the biggest two say enough
        [a, b, ..] => format!("{a} and {b}"),
    }
}
/// `5 seconds`, `1 minute and 30 seconds`, `a tick`, `1:30`, `2h30m`.
pub fn parse_span(s: &str) -> Option<i64> {
    let s = s.trim().to_lowercase();
    let mut clock = s.split(':');
    if s.contains(':') {
        let nums: Vec<f64> = clock.by_ref().map(|p| p.parse::<f64>().ok().filter(|n| *n >= 0.0)).collect::<Option<_>>()?;
        let total = match nums[..] {
            [m, s] => m * 60.0 + s,
            [h, m, s] => h * 3600.0 + m * 60.0 + s,
            _ => return None,
        };
        return Some((total * 1000.0) as i64);
    }
    let mut total = 0.0;
    let mut words: Vec<String> = vec![];
    for w in s.replace(',', " ").split_whitespace() {
        // 5s, 2h30m
        let mut part = String::new();
        let mut digits = w.starts_with(|c: char| c.is_ascii_digit());
        for c in w.chars() {
            let d = c.is_ascii_digit() || c == '.';
            if d != digits {
                words.push(std::mem::take(&mut part));
                digits = d;
            }
            part.push(c);
        }
        words.push(part);
    }
    let mut words = words.into_iter().peekable();
    let mut any = false;
    while let Some(w) = words.next() {
        if w == "and" && any {
            continue;
        }
        let n = match &*w {
            "a" | "an" | "one" => 1.0,
            w => w.parse::<f64>().ok().filter(|n| n.is_finite())?,
        };
        let mut unit = words.next()?;
        let mut scale = 1.0;
        if ["minecraft", "mc"].contains(&&*unit) {
            scale = 1.0 / 72.0;
            unit = words.next()?;
        } else if ["real", "rl", "irl"].contains(&&*unit) {
            unit = words.next()?;
        }
        let len = match unit.trim_end_matches('s') {
            "tick" | "t" => 50.0,
            "" | "second" | "sec" => 1000.0,
            "minute" | "min" | "m" => 60_000.0,
            "hour" | "h" | "hr" => 3_600_000.0,
            "day" | "d" => 86_400_000.0,
            "week" | "w" => 7.0 * 86_400_000.0,
            "month" | "mo" => 30.0 * 86_400_000.0,
            "year" | "y" => 365.0 * 86_400_000.0,
            "millisecond" | "milli" => 1.0,
            _ => return None,
        };
        total += n * len * scale;
        any = true;
    }
    any.then_some(total as i64)
}
/// `7:00`, `7:30pm`, `8 am`, as ticks of the day.
pub fn parse_time(s: &str) -> Option<i32> {
    let s = s.trim().to_lowercase();
    let (body, half) = match (s.strip_suffix("am"), s.strip_suffix("pm")) {
        (Some(b), _) => (b.trim().to_owned(), Some(0)),
        (_, Some(b)) => (b.trim().to_owned(), Some(12)),
        _ => (s, None),
    };
    let (h, m) = match body.split_once(':') {
        Some((h, m)) if m.len() == 2 => (h.parse::<i32>().ok()?, m.parse::<i32>().ok()?),
        None if half.is_some() => (body.parse::<i32>().ok()?, 0),
        _ => return None,
    };
    let h = match half {
        Some(add) if (1..=12).contains(&h) => h % 12 + add,
        None if (0..24).contains(&h) => h,
        _ => return None,
    };
    (0..60).contains(&m).then(|| ((h * 1000 + m * 1000 / 60) - 6000).rem_euclid(24000))
}
fn time_text(t: i32) -> String {
    let minutes = ((t + 6000).rem_euclid(24000) as f64 * 0.06 + 1e-6) as i32;
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

thread_local!(pub static TIME_ZONE: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) });
/// Year, month, day, hour, minute, second, weekday (0 is Sunday) in the configured time zone.
pub fn date_parts(ms: i64) -> (i64, u32, u32, u32, u32, u32, u32) {
    let s = ms.div_euclid(1000) + (TIME_ZONE.get() * 3600.0) as i64;
    let (days, sec) = (s.div_euclid(86400), s.rem_euclid(86400) as u32);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = ((doy - (153 * mp + 2) / 5 + 1) as u32, if mp < 10 { mp + 3 } else { mp - 9 } as u32);
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, sec / 3600, sec / 60 % 60, sec % 60, (days + 4).rem_euclid(7) as u32)
}
/// Writes a date with a pattern such as `dd.MM.yyyy HH:mm`.
pub fn format_date(ms: i64, pattern: &str) -> String {
    const MONTHS: [&str; 12] =
        ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    let (y, mo, d, h, mi, s, w) = date_parts(ms);
    let mut out = String::new();
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            if chars.peek() == Some(&'\'') {
                out.extend(chars.next());
                continue;
            }
            out.extend(chars.by_ref().take_while(|c| *c != '\''));
            continue;
        }
        let mut n = 1;
        while c.is_ascii_alphabetic() && chars.peek() == Some(&c) {
            chars.next();
            n += 1;
        }
        let num = |v: u32| format!("{v:0n$}");
        out += &match c {
            'y' if n == 2 => format!("{:02}", y % 100),
            'y' | 'u' => y.to_string(),
            'M' | 'L' if n >= 4 => MONTHS[mo as usize - 1].into(),
            'M' | 'L' if n == 3 => MONTHS[mo as usize - 1][..3].into(),
            'M' | 'L' => num(mo),
            'd' => num(d),
            'E' if n >= 4 => DAYS[w as usize].into(),
            'E' => DAYS[w as usize][..3].into(),
            'H' => num(h),
            'k' => num(if h == 0 { 24 } else { h }),
            'h' => num(if h % 12 == 0 { 12 } else { h % 12 }),
            'K' => num(h % 12),
            'm' => num(mi),
            's' => num(s),
            'S' => format!("{:03}", ms.rem_euclid(1000)).chars().take(n).collect(),
            'a' => if h < 12 { "AM" } else { "PM" }.into(),
            'z' | 'Z' | 'X' => {
                let z = TIME_ZONE.get();
                if z == 0.0 { "UTC".into() } else { format!("UTC{}{}", if z > 0.0 { "+" } else { "" }, number(z)) }
            }
            c => c.to_string(),
        };
    }
    out
}

fn plain_name(id: &str) -> String {
    id.replace('_', " ")
}
pub fn item_text(i: &ItemValue) -> String {
    let mut out = String::new();
    if i.item.amount() > 1 {
        out += &format!("{} ", i.item.amount());
    }
    out += &plain_name(i.id());
    let ench = i.enchantments();
    for (n, (name, level)) in ench.iter().enumerate() {
        out += if n == 0 { " of " } else if n + 1 == ench.len() { " and " } else { ", " };
        out += &format!("{} {level}", plain_name(name));
    }
    out
}
fn dir_text(steps: &[Step]) -> String {
    let mut parts = vec![];
    let mut say = |n: f64, plus: &str, minus: &str| {
        if n != 0.0 {
            parts.push(format!("{} blocks {}", number(n.abs()), if n > 0.0 { plus } else { minus }));
        }
    };
    for s in steps {
        match *s {
            Step::World(x, y, z) => {
                say(x, "east", "west");
                say(y, "above", "below");
                say(z, "south", "north");
            }
            Step::Look(f, r, _) => {
                say(f, "in front", "behind");
                say(r, "right", "left");
            }
        }
    }
    parts.join(" ")
}

impl Value {
    pub fn ty(&self) -> Ty {
        match self {
            Value::Num(_) => types::NUM,
            Value::Bool(_) => types::BOOL,
            Value::Text(_) => types::TEXT,
            Value::Player(_) => types::PLAYER,
            Value::Entity(_) => types::ENTITY,
            Value::Block(..) => types::BLOCK,
            Value::Loc(_) => types::LOC,
            Value::World(_) => types::WORLD,
            Value::Item(_) => types::ITEM,
            Value::Vector(_) => types::VECTOR,
            Value::Span(_) => types::SPAN,
            Value::Date(_) => types::DATE,
            Value::Time(_) => types::TIME,
            Value::Mode(_) => types::MODE,
            Value::Color(_) => types::COLOR,
            Value::Kind(_) => types::KIND,
            Value::Ench(..) => types::ENCH,
            Value::Effect(_) => types::EFFECT,
            Value::Inv(_) => types::INV,
            Value::Slot(..) => types::SLOT,
            Value::Bar(_) => types::BAR,
            Value::Console => types::CONSOLE,
            Value::Dir(_) => types::DIR,
            Value::Queue(_) => types::QUEUE,
            Value::Function(_) => types::FUNC,
            Value::Word(t, _) => *t,
        }
    }
    /// How it looks in text.
    pub fn show(&self) -> Rc<str> {
        match self {
            Value::Text(t) => t.clone(),
            Value::Player(p) => player_name(*p),
            Value::Word(types::TAG, w) => w.split_once(' ').map_or(&**w, |t| t.1).into(),
            Value::Word(_, w) => w.clone(),
            Value::Num(n) => number(*n).into(),
            Value::Bool(b) => if *b { "true" } else { "false" }.into(),
            Value::Entity(e) => text::from_game(&e.display_name()).into(),
            Value::Block(w, p, kind) => match kind {
                Some(k) => plain_name(k.split('[').next().unwrap_or(k)).into(),
                None => plain_name(w.block(*p).name()).into(),
            },
            Value::Loc(l) => {
                let look = if l.yaw == 0.0 && l.pitch == 0.0 { String::new() } else { format!(" (yaw: {}, pitch: {})", number(l.yaw as f64), number(l.pitch as f64)) };
                format!("x: {}, y: {}, z: {}{look} in '{}'", number(l.pos.x), number(l.pos.y), number(l.pos.z), world_name(l.world)).into()
            }
            Value::World(w) => world_name(*w).into(),
            Value::Item(i) => item_text(i).into(),
            Value::Vector(v) => format!("x: {}, y: {}, z: {}", number(v.x), number(v.y), number(v.z)).into(),
            Value::Span(s) => span_text(*s).into(),
            Value::Date(d) => format_date(*d, "yyyy-MM-dd HH:mm").into(),
            Value::Time(t) => time_text(*t).into(),
            Value::Mode(m) => MODES.iter().find(|x| x.1 == *m).map_or("", |m| m.0).into(),
            Value::Color(c) => text::color_name(*c).into(),
            Value::Kind(k) => plain_name(k).into(),
            Value::Ench(n, 0) => plain_name(n).into(),
            Value::Ench(n, l) => format!("{} {l}", plain_name(n)).into(),
            Value::Effect(e) => plain_name(e).into(),
            Value::Inv(Inv::Player(p)) => format!("inventory of {}", player_name(*p)).into(),
            Value::Inv(Inv::Menu(m)) => format!("inventory named {}", m.title.borrow()).into(),
            Value::Inv(Inv::World(c)) => match c.block() {
                Some(b) => format!("inventory of {}", plain_name(b.name())).into(),
                None => c.entity().map_or("ender chest".into(), |e| format!("inventory of {}", plain_name(&e.kind())).into()),
            },
            Value::Slot(i, n) => match i.get(*n) {
                Some(i) if !i.is_empty() => item_text(&ItemValue::new(i)).into(),
                _ => "air".into(),
            },
            Value::Bar(_) => "boss bar".into(),
            Value::Console => "CONSOLE".into(),
            Value::Dir(d) => dir_text(d).into(),
            Value::Queue(q) => format!("queue of {}", q.len()).into(),
            Value::Function(f) => f.clone(),
        }
    }
    /// How it looks in the name of a variable.
    pub fn key(&self) -> Rc<str> {
        match self {
            Value::Player(p) => entity_uuid((*p).into()).into(),
            Value::Entity(e) => entity_uuid(*e).into(),
            Value::Block(w, p, _) => format!("{}:{},{},{}", world_name(*w), p.x, p.y, p.z).into(),
            Value::Loc(l) => format!("{}:{},{},{}", world_name(l.world), number(l.pos.x), number(l.pos.y), number(l.pos.z)).into(),
            v => v.show(),
        }
    }
    pub fn num(&self) -> Option<f64> {
        if let Value::Num(n) = self { Some(*n) } else { None }
    }
    pub fn entity(&self) -> Option<Entity> {
        match self {
            Value::Player(p) => Some((*p).into()),
            Value::Entity(e) => Some(*e),
            _ => None,
        }
    }
    pub fn location(&self) -> Option<Location> {
        match self {
            Value::Loc(l) => Some(*l),
            Value::Block(w, p, _) => Some(w.at(*p)),
            Value::Player(p) => p.is_online().then(|| p.location()),
            Value::Entity(e) => e.exists().then(|| e.location()),
            Value::Slot(Inv::Player(p), _) => Some(p.location()),
            Value::Slot(Inv::World(c), _) | Value::Inv(Inv::World(c)) => c.block().map(|b| b.world().at(b.pos)).or_else(|| Some(c.entity()?.location())),
            _ => None,
        }
    }
    pub fn item(&self) -> Option<Rc<ItemValue>> {
        match self {
            Value::Item(i) => Some(i.clone()),
            Value::Slot(i, n) => Some(Rc::new(ItemValue::new(i.get(*n)?))),
            Value::Block(w, p, kind) => {
                let id = kind.as_ref().map_or_else(|| w.block(*p).name().into(), |k| k.split('[').next().unwrap_or(k).to_owned());
                Some(Rc::new(ItemValue::of(&id)))
            }
            _ => None,
        }
    }
    /// Turns it into one of these types, if that makes sense.
    pub fn to(&self, want: Ty) -> Option<Value> {
        if self.ty().has(want) {
            return Some(self.clone());
        }
        let is = |t: Ty| want.has(t);
        match self {
            Value::Entity(e) if is(types::PLAYER) => return e.as_player().map(Value::Player),
            Value::Player(p) if is(types::ENTITY) => return Some(Value::Player(*p)),
            Value::Player(p) if is(types::INV) => return Some(Value::Inv(Inv::Player(*p))),
            Value::Block(w, p, _) if is(types::INV) => return w.block(*p).container().map(|c| Value::Inv(Inv::World(c))),
            Value::Entity(e) if is(types::INV) => return e.container().map(|c| Value::Inv(Inv::World(c))),
            Value::Loc(l) if is(types::BLOCK) => return Some(Value::Block(l.world, l.pos.block(), None)),
            Value::Num(n) if is(types::TEXT) => return Some(number(*n).into()),
            _ => {}
        }
        if is(types::ITEM) {
            if let Some(i) = self.item() {
                return Some(Value::Item(i));
            }
        }
        if is(types::LOC) {
            return self.location().map(Value::Loc);
        }
        None
    }
    /// For saving. `None` for things that only exist while the server runs.
    pub fn save(&self) -> Option<Json> {
        let place = |l: &Location| json!([world_name(l.world), l.pos.x, l.pos.y, l.pos.z, l.yaw, l.pitch]);
        Some(match self {
            Value::Num(n) if n.is_finite() => json!(n),
            Value::Num(n) => json!({"t": "num", "v": number(*n)}),
            Value::Bool(b) => json!(b),
            Value::Text(t) => json!(&**t),
            Value::Player(p) => json!({"t": "player", "v": entity_uuid((*p).into()), "name": &*player_name(*p)}),
            Value::Entity(e) => json!({"t": "entity", "v": entity_uuid(*e)}),
            Value::Block(w, p, _) => json!({"t": "block", "v": [world_name(*w), p.x, p.y, p.z]}),
            Value::Loc(l) => json!({"t": "location", "v": place(l)}),
            Value::World(w) => json!({"t": "world", "v": world_name(*w)}),
            Value::Item(i) => json!({"t": "item", "v": i.item, "kinds": i.kinds.iter().map(|k| &**k).collect::<Vec<_>>()}),
            Value::Slot(..) => return self.item().and_then(|i| Value::Item(i).save()),
            Value::Vector(v) => json!({"t": "vector", "v": [v.x, v.y, v.z]}),
            Value::Span(s) => json!({"t": "timespan", "v": s}),
            Value::Date(d) => json!({"t": "date", "v": d}),
            Value::Time(t) => json!({"t": "time", "v": t}),
            Value::Mode(_) => json!({"t": "gamemode", "v": &*self.show()}),
            Value::Color(c) => json!({"t": "color", "v": c}),
            Value::Kind(k) => json!({"t": "entitytype", "v": &**k}),
            Value::Ench(n, l) => json!({"t": "enchantment", "v": &**n, "level": l}),
            Value::Effect(e) => json!({"t": "effect", "v": &**e}),
            Value::Queue(q) => json!({"t": "queue", "v": q.iter().filter_map(Value::save).collect::<Vec<_>>()}),
            Value::Function(f) => json!({"t": "function", "v": &**f}),
            Value::Word(t, w) => json!({"t": t.to_string(), "word": &**w}),
            Value::Inv(_) | Value::Bar(_) | Value::Console | Value::Dir(_) => return None,
        })
    }
    pub fn load(j: &Json) -> Option<Value> {
        let o = match j {
            Json::Number(n) => return n.as_f64().map(Value::Num),
            Json::Bool(b) => return Some(Value::Bool(*b)),
            Json::String(s) => return Some(Value::Text(s.as_str().into())),
            Json::Object(o) => o,
            _ => return None,
        };
        let (t, v) = (o.get("t")?.as_str()?, o.get("v").unwrap_or(&Json::Null));
        if let Some(w) = o.get("word") {
            return Some(Value::Word(types::by_name(t)?.0, w.as_str()?.into()));
        }
        let n = |i: usize| v.get(i).and_then(Json::as_f64);
        let place = || Some(Location { world: world(v.get(0)?.as_str()?)?, pos: Pos::new(n(1)?, n(2)?, n(3)?), yaw: n(4)? as f32, pitch: n(5)? as f32 });
        Some(match t {
            "num" => Value::Num(v.as_str()?.parse().ok()?),
            "player" => {
                let p = player_from_uuid(v.as_str()?)?;
                if let Some(name) = o.get("name").and_then(Json::as_str) {
                    PLAYER_NAMES.with_borrow_mut(|n| n.entry(p).or_insert_with(|| name.into()).clone());
                }
                Value::Player(p)
            }
            "entity" => Value::Entity(entity_from_uuid(v.as_str()?)?),
            "block" => Value::Block(world(v.get(0)?.as_str()?)?, BlockPos::new(n(1)? as i32, n(2)? as i32, n(3)? as i32), None),
            "location" => Value::Loc(place()?),
            "world" => Value::World(world(v.as_str()?)?),
            "item" => {
                let kinds: Vec<Rc<str>> = o.get("kinds")?.as_array()?.iter().filter_map(|k| Some(k.as_str()?.into())).collect();
                if kinds.is_empty() {
                    return None;
                }
                Value::Item(Rc::new(ItemValue { kinds: kinds.into(), item: serde_json::from_value(v.clone()).ok()? }))
            }
            "vector" => Value::Vector(Pos::new(n(0)?, n(1)?, n(2)?)),
            "timespan" => Value::Span(v.as_i64()?),
            "date" => Value::Date(v.as_i64()?),
            "time" => Value::Time(v.as_i64()? as i32),
            "gamemode" => Value::Mode(MODES.iter().find(|m| Some(m.0) == v.as_str())?.1),
            "color" => Value::Color(v.as_u64()? as u32),
            "entitytype" => Value::Kind(v.as_str()?.into()),
            "enchantment" => Value::Ench(v.as_str()?.into(), o.get("level")?.as_i64()? as i32),
            "effect" => Value::Effect(v.as_str()?.into()),
            "queue" => Value::Queue(v.as_array()?.iter().filter_map(Value::load).collect()),
            "function" => Value::Function(v.as_str()?.into()),
            _ => return None,
        })
    }
}

pub fn world_name(w: World) -> &'static str {
    if w == gourd_plugin::nether() {
        "world_nether"
    } else if w == gourd_plugin::the_end() {
        "world_the_end"
    } else {
        "world"
    }
}
pub fn world(name: &str) -> Option<World> {
    Some(match name.to_lowercase().trim_start_matches("minecraft:") {
        "world" | "overworld" | "the overworld" => gourd_plugin::overworld(),
        "world_nether" | "nether" | "the_nether" | "the nether" => gourd_plugin::nether(),
        "world_the_end" | "end" | "the_end" | "the end" | "world_end" => gourd_plugin::the_end(),
        _ => return None,
    })
}

/// Where the slots of a player's inventory are: 0 to 8 hotbar, 9 to 35 the rest, 36 boots to 39 helmet, 40 off hand.
pub fn player_slot(n: usize) -> Option<gourd_plugin::Slot> {
    use gourd_plugin::Slot;
    Some(match n {
        0..=8 => Slot::Hotbar(n as u8),
        9..=35 => Slot::Main(n as u8 - 9),
        36 => Slot::Boots,
        37 => Slot::Leggings,
        38 => Slot::Chestplate,
        39 => Slot::Helmet,
        40 => Slot::OffHand,
        _ => return None,
    })
}
impl Inv {
    pub fn get(&self, n: usize) -> Option<Item> {
        match self {
            Inv::Player(p) => player_slot(n).map(|s| p.item(s)),
            Inv::Menu(m) => m.items.borrow().get(n).cloned(),
            Inv::World(c) => (n < c.size()).then(|| c.item(n)),
        }
    }
    /// Everything in it, with the numbers of the slots. Asks the server only once.
    pub fn filled(&self) -> Vec<(usize, Item)> {
        match self {
            Inv::World(c) => c.items(),
            i => (0..i.size()).filter_map(|n| Some((n, i.get(n).filter(|i| !i.is_empty())?))).collect(),
        }
    }
    pub fn size(&self) -> usize {
        match self {
            Inv::Player(_) => 41,
            Inv::Menu(m) => m.items.borrow().len(),
            Inv::World(c) => c.size(),
        }
    }
    pub fn same(&self, o: &Inv) -> bool {
        match (self, o) {
            (Inv::Player(a), Inv::Player(b)) => a == b,
            (Inv::Menu(a), Inv::Menu(b)) => Rc::ptr_eq(a, b),
            (Inv::World(a), Inv::World(b)) => a == b,
            _ => false,
        }
    }
}

/// Are two values the same? `None` if they can't be compared.
pub fn equal(a: &Value, b: &Value) -> Option<bool> {
    use Value::*;
    Some(match (a, b) {
        (Num(a), Num(b)) => (a - b).abs() < 1e-10 || a == b,
        (Bool(a), Bool(b)) => a == b,
        (Text(a), Text(b)) => a == b || a.to_lowercase() == b.to_lowercase(),
        (Player(a), Player(b)) => a == b,
        (Entity(_) | Player(_), Entity(_) | Player(_)) => a.entity() == b.entity(),
        (World(a), World(b)) => a == b,
        (Vector(a), Vector(b)) => a.distance(*b) < 1e-6,
        (Span(a), Span(b)) | (Date(a), Date(b)) => a == b,
        (Time(a), Time(b)) => a == b,
        (Mode(a), Mode(b)) => a == b,
        (Color(a), Color(b)) => a == b,
        (Kind(a), Kind(b)) => a == b || names::entity_is(a, b),
        (Ench(a, x), Ench(b, y)) => a == b && (x == y || *x == 0 || *y == 0),
        (Effect(a), Effect(b)) => a == b,
        (Inv(a), Inv(b)) => a.same(b),
        (Slot(a, x), Slot(b, y)) if a.same(b) && x == y => true,
        (Bar(a), Bar(b)) => a == b,
        (Console, Console) => true,
        (Word(t, a), Word(u, b)) if t == u => a == b,
        (Queue(a), Queue(b)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| equal(a, b) == Some(true)),
        (Function(a), Function(b)) => a.eq_ignore_ascii_case(b),
        (Entity(_) | Player(_), Kind(k)) => is_kind(a, k),
        (Kind(k), Entity(_) | Player(_)) => is_kind(b, k),
        (Block(w, p, _), Block(v, q, _)) => w == v && p == q,
        (Block(w, p, None), Item(i)) | (Item(i), Block(w, p, None)) => {
            let b = w.block(*p);
            i.kinds.iter().any(|k| block_is(b.name(), b.full_name(), k))
        }
        (Loc(a), Loc(b)) => a.world == b.world && a.pos.distance(b.pos) < 1e-6 && a.yaw == b.yaw && a.pitch == b.pitch,
        (Loc(l), Block(w, p, _)) | (Block(w, p, _), Loc(l)) => l.world == *w && l.pos.block() == *p,
        (Item(_) | Slot(..) | Block(..), Item(_) | Slot(..) | Block(..)) => {
            let (x, y) = (a.item()?, b.item()?);
            let both = |x: &ItemValue, y: &ItemValue| x.kinds.len() > 1 || y.kinds.len() == 1 && x.matches(&y.item);
            x.kinds.iter().any(|k| y.kinds.contains(k)) && if x.kinds.len() > 1 { both(&x, &y) } else { y.matches(&x.item) }
        }
        (Text(_), Num(_) | Bool(_)) | (Num(_) | Bool(_), Text(_)) => return None,
        (Text(t), o) | (o, Text(t)) => t.to_lowercase() == o.show().to_lowercase(),
        _ => return None,
    })
}
/// Does a block fit a name, which can have properties as in `oak_stairs[facing=east]`?
pub fn block_is(name: &str, full: &str, wanted: &str) -> bool {
    match wanted.split_once('[') {
        None => name == wanted || (name.ends_with("_air") && wanted == "air"),
        Some((id, props)) => id == name && props.trim_end_matches(']').split(',').all(|p| full.contains(p.trim())),
    }
}
pub fn is_kind(v: &Value, kind: &str) -> bool {
    match v {
        Value::Player(_) => names::entity_is("player", kind),
        Value::Entity(e) => names::entity_is(&e.kind(), kind),
        _ => false,
    }
}
pub fn compare(a: &Value, b: &Value) -> Option<Ordering> {
    use Value::*;
    match (a, b) {
        (Num(a), Num(b)) => a.partial_cmp(b),
        (Span(a), Span(b)) | (Date(a), Date(b)) => Some(a.cmp(b)),
        (Time(a), Time(b)) => Some(a.cmp(b)),
        (Text(a), Text(b)) => Some(a.to_lowercase().cmp(&b.to_lowercase())),
        (Vector(a), Vector(b)) => a.length().partial_cmp(&b.length()),
        _ => None,
    }
}

/// `+`, `-`, `*`, `/`, `^`.
pub fn arithmetic(op: char, a: &Value, b: &Value) -> Option<Value> {
    use Value::*;
    let int = |v: f64| if v.is_finite() { v.clamp(-9e15, 9e15) as i64 } else { 0 };
    Some(match (op, a, b) {
        (op, Num(a), Num(b)) => Num(match op {
            '+' => a + b,
            '-' => a - b,
            '*' => a * b,
            '/' => a / b,
            _ => a.powf(*b),
        }),
        ('+', Text(_), _) | ('+', _, Text(_)) => format!("{}{}", a.show(), b.show()).into(),
        ('+', Span(a), Span(b)) => Span(a.saturating_add(*b)),
        ('-', Span(a), Span(b)) => Span((a - b).max(0)),
        ('/', Span(a), Span(b)) => Num(*a as f64 / *b as f64),
        ('*', Span(s), Num(n)) | ('*', Num(n), Span(s)) => Span(int(*s as f64 * n).max(0)),
        ('/', Span(s), Num(n)) => Span(int(*s as f64 / n).max(0)),
        ('+', Date(d), Span(s)) | ('+', Span(s), Date(d)) => Date(d.saturating_add(*s)),
        ('-', Date(d), Span(s)) => Date(d.saturating_sub(*s)),
        ('-', Date(a), Date(b)) => Span((a - b).abs()),
        ('+', Time(t), Span(s)) => Time((*t as i64 + s / 50).rem_euclid(24000) as i32),
        ('-', Time(t), Span(s)) => Time((*t as i64 - s / 50).rem_euclid(24000) as i32),
        (op, Vector(a), Vector(b)) => Vector(match op {
            '+' => *a + *b,
            '-' => *a - *b,
            '*' => Pos::new(a.x * b.x, a.y * b.y, a.z * b.z),
            '/' => Pos::new(a.x / b.x, a.y / b.y, a.z / b.z),
            _ => return None,
        }),
        ('*', Vector(v), Num(n)) | ('*', Num(n), Vector(v)) => Vector(*v * *n),
        ('/', Vector(v), Num(n)) => Vector(*v * (1.0 / n)),
        ('+', _, Vector(v)) => {
            let mut l = a.location()?;
            l.pos = l.pos + *v;
            Loc(l)
        }
        ('-', _, Vector(v)) => {
            let mut l = a.location()?;
            l.pos = l.pos - *v;
            Loc(l)
        }
        ('-', Loc(a), Loc(b)) => Vector(a.pos - b.pos),
        _ => return None,
    })
}

/// Everything a written word can mean, for the wanted types. The most likely comes first.
pub fn literals(s: &str, want: Ty) -> Vec<Value> {
    let s = s.trim();
    let mut out = vec![];
    if s.is_empty() || s.contains(['"', '{']) || s.trim_end_matches('%').contains('%') {
        return out;
    }
    let low = s.to_lowercase();
    let is = |t: Ty| want.has(t);
    if is(types::NUM) {
        let hex = low.strip_prefix("0x").and_then(|h| i64::from_str_radix(h, 16).ok()).map(|n| n as f64);
        let digits = low.starts_with(|c: char| c.is_ascii_digit() || "+-.".contains(c)) && low.ends_with(|c: char| c.is_ascii_digit());
        let n = low.replace('_', "").parse::<f64>().ok().filter(|_| digits && !low.contains('e'));
        let percent = low.strip_suffix('%').and_then(|p| p.parse::<f64>().ok()).map(|p| p / 100.0);
        if let Some(n) = hex.or(n).or(percent) {
            return vec![Value::Num(n)];
        }
    }
    if is(types::BOOL) {
        match &*low {
            "true" | "yes" | "on" => return vec![true.into()],
            "false" | "no" | "off" => return vec![false.into()],
            _ => {}
        }
    }
    if is(types::SPAN) && !(want == types::ANY && low.contains(':')) {
        // `every second`
        let one = (want == types::SPAN && ["tick", "second", "minute", "hour", "day"].contains(&&*low)).then(|| format!("1 {low}"));
        if let Some(v) = parse_span(one.as_deref().unwrap_or(&low)) {
            return vec![Value::Span(v)];
        }
    }
    if is(types::TIME) {
        out.extend(parse_time(&low).map(Value::Time));
    }
    if is(types::MODE) {
        out.extend(MODES.iter().find(|m| low == m.0 || low.strip_suffix(" mode") == Some(m.0)).map(|m| Value::Mode(m.1)));
    }
    let bare = ["a ", "an ", "the ", "any ", "all ", "every ", "all of the "].iter().filter_map(|a| low.strip_prefix(a)).last().unwrap_or(&low);
    if is(types::COLOR) {
        out.extend(text::color(&low).map(Value::Color));
    }
    if is(types::EFFECT) {
        let name = low.strip_prefix("potion of ").unwrap_or(&low);
        out.extend(names::find(NameKind::Effect, name).map(Value::Effect));
    }
    if is(types::ENCH) {
        let (name, level) = match low.rsplit_once(' ') {
            Some((n, l)) if l.parse::<i32>().is_ok() => (n, l.parse().unwrap_or(0)),
            _ => (&*low, 0),
        };
        out.extend(names::find(NameKind::Enchantment, name).map(|n| Value::Ench(n, level)));
    }
    if is(types::ITEM) {
        out.extend(item_literal(&low).map(|i| Value::Item(Rc::new(i))));
    }
    if is(types::KIND) {
        if let Some(k) = names::entity(bare) {
            let v = Value::Kind(k);
            // `a zombie` is a mob, `an egg` an item
            let name = bare.replace(' ', "_");
            let item = [Some(&*name), name.strip_suffix('s')].into_iter().flatten().any(|n| names::exists(NameKind::Item, n));
            if out.is_empty() { out.push(v) } else if item { out.push(v) } else { out.insert(0, v) }
        }
    }
    if is(types::WEATHER) {
        let w = match &*low {
            "clear" | "sun" | "sunny" | "clear weather" => Some("clear"),
            "rain" | "rainy" | "raining" => Some("rain"),
            "thunder" | "thunderstorm" | "storm" | "stormy" | "thundering" => Some("thunder"),
            _ => None,
        };
        out.extend(w.map(|w| Value::Word(types::WEATHER, w.into())));
    }
    if is(types::ENVIRONMENT) {
        let w = match &*low {
            "normal" | "overworld" => Some("normal"),
            "nether" | "the nether" => Some("nether"),
            "end" | "the end" => Some("the end"),
            _ => None,
        };
        out.extend(w.map(|w| Value::Word(types::ENVIRONMENT, w.into())));
    }
    if is(types::CAUSE) {
        let low = match &*low {
            "entity attack" | "sweep attack" => "attack",
            "fire tick" | "burning" => "burn",
            "block explosion" | "entity explosion" | "blast" => "explosion",
            "lightning strike" => "lightning",
            "hunger" => "starvation",
            "suicide" => "unknown",
            l => l,
        };
        out.extend(CAUSES.iter().find(|c| **c == low).map(|c| Value::Word(types::CAUSE, (*c).into())));
    }
    if is(types::CLICK) {
        let c = match &*low {
            "left click" | "left" | "left mouse" | "lmb" => "left mouse button",
            "right click" | "right" | "right mouse" | "rmb" => "right mouse button",
            c => c,
        };
        out.extend(CLICKS.iter().find(|x| **x == c).map(|c| Value::Word(types::CLICK, (*c).into())));
    }
    if is(types::BIOME) {
        out.extend(names::find(NameKind::Biome, &low).map(|b| Value::Word(types::BIOME, plain_name(&b).into())));
    }
    if is(types::PARTICLE) {
        out.extend(names::find(NameKind::Particle, &low).map(|p| Value::Word(types::PARTICLE, p)));
    }
    if is(types::SOUND) && s.contains(['.', '_']) {
        out.extend(names::sound(&low).map(|p| Value::Word(types::SOUND, p)));
    }
    if is(types::CONSOLE) && ["console", "the console", "server", "the server"].contains(&&*low) {
        out.push(Value::Console);
    }
    if is(types::WORLD) && ["overworld", "the overworld", "world_nether", "world_the_end"].contains(&&*low) {
        out.extend(world(&low).map(Value::World));
    }
    out
}

/// `5 of diamond sword of sharpness 3 and unbreaking 1`, `any log`, `oak stairs[facing=east]`.
fn item_literal(s: &str) -> Option<ItemValue> {
    let mut rest = s;
    let mut count = 1;
    for a in ["a ", "an ", "the ", "any ", "all ", "every "] {
        if let Some(r) = rest.strip_prefix(a) {
            rest = r;
            break;
        }
    }
    if let Some((n, r)) = rest.split_once(' ') {
        if let Ok(n) = n.parse::<i32>() {
            count = n;
            rest = r.trim_start().strip_prefix("of ").unwrap_or(r.trim_start());
        }
    }
    for a in ["any ", "every "] {
        rest = rest.strip_prefix(a).unwrap_or(rest);
    }
    if let Some((name, props)) = rest.split_once('[') {
        let name = names::items(name)?;
        let ok = props.ends_with(']') && props[..props.len() - 1].split(',').all(|p| p.split_once('=').is_some_and(|(k, v)| !k.trim().is_empty() && !v.trim().is_empty()));
        if !ok || !names::exists(NameKind::Block, &name[0]) {
            return None;
        }
        let kinds: Vec<Rc<str>> = name.iter().map(|n| format!("{n}[{}", props.replace(' ', "")).into()).collect();
        return Some(ItemValue { item: raw_item(&name[0], count), kinds: kinds.into() });
    }
    let plain = |name: &str, count: i32| names::items(name).map(|k| ItemValue { item: raw_item(&k[0], count), kinds: k });
    if let Some(i) = plain(rest, count) {
        return Some(i);
    }
    // enchanted
    let (name, list) = rest.split_once(" of ")?;
    let mut i = plain(name, count)?;
    let mut all = vec![];
    for e in list.split(',').flat_map(|e| e.split(" and ")) {
        let e = e.trim();
        let (n, l) = e.rsplit_once(' ').and_then(|(n, l)| Some((n, l.parse::<i32>().ok()?))).unwrap_or((e, 1));
        all.push((names::find(NameKind::Enchantment, n)?, l));
    }
    i.item = with_enchantments(&i.item, &all);
    Some(i)
}
pub fn with_enchantments(i: &Item, list: &[(Rc<str>, i32)]) -> Item {
    let mut v = serde_json::to_value(i).unwrap_or_default();
    v["enchantments"] = list.iter().filter(|e| e.1 > 0).map(|(n, l)| json!([&**n, (*l).min(255)])).collect::<Vec<_>>().into();
    serde_json::from_value(v).unwrap_or_else(|_| i.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lit(s: &str, t: Ty) -> String {
        names::load_for_tests();
        literals(s, t).first().map_or("-".into(), |v| v.show().to_string())
    }
    #[test]
    fn numbers() {
        assert_eq!(number(5.0), "5");
        assert_eq!(number(1.005), "1.01");
        assert_eq!(number(-0.001), "0");
        assert_eq!(number(1234567.5), "1234567.5");
        assert_eq!(number(3.14159), "3.14");
    }
    #[test]
    fn spans() {
        assert_eq!(parse_span("1 minute and 30 seconds"), Some(90_000));
        assert_eq!(parse_span("a tick"), Some(50));
        assert_eq!(parse_span("5 ticks"), Some(250));
        assert_eq!(parse_span("1.5 seconds"), Some(1500));
        assert_eq!(parse_span("2h30m"), Some(9_000_000));
        assert_eq!(parse_span("1:30"), Some(90_000));
        assert_eq!(parse_span("5 apples"), None);
        assert_eq!(span_text(90_000), "1 minute and 30 seconds");
        assert_eq!(span_text(50), "0.05 seconds");
        assert_eq!(span_text(3_600_000), "1 hour");
    }
    #[test]
    fn times_and_dates() {
        assert_eq!(parse_time("7:00"), Some(1000));
        assert_eq!(parse_time("6pm"), Some(12000));
        assert_eq!(time_text(13000), "19:00");
        assert_eq!(format_date(1_700_000_000_000, "EEE dd.MM.yyyy HH:mm:ss 'x'"), "Tue 14.11.2023 22:13:20 x");
    }
    #[test]
    fn items() {
        assert_eq!(lit("5 diamonds", types::ITEM), "5 diamond");
        assert_eq!(lit("a diamond sword of sharpness 3 and unbreaking 1", types::ITEM), "diamond sword of sharpness 3 and unbreaking 1");
        assert_eq!(lit("3 of any log", types::ITEM).split(' ').next(), Some("3"));
        assert_eq!(lit("oak stairs[facing=east]", types::ITEM), "oak stairs[facing=east]");
        assert_eq!(lit("blah", types::ANY), "-");
        assert_eq!(lit("50%", types::NUM), "0.5");
        assert_eq!(lit("zombie", types::ANY), "zombie");
    }
    #[test]
    fn saving() {
        names::load_for_tests();
        for (s, t) in [("5", types::NUM), ("5 seconds", types::SPAN), ("3 diamonds", types::ITEM), ("red", types::COLOR), ("creative", types::MODE), ("speed", types::EFFECT), ("sharpness 2", types::ENCH), ("rain", types::WEATHER)] {
            let v = literals(s, t).remove(0);
            let back = Value::load(&v.save().unwrap()).unwrap();
            assert_eq!(equal(&v, &back), Some(true), "{s}");
        }
    }
    #[test]
    fn calculating() {
        let n = |v: f64| Value::Num(v);
        assert_eq!(arithmetic('^', &n(2.0), &n(3.0)).unwrap().num(), Some(8.0));
        assert_eq!(&*arithmetic('+', &"a".into(), &n(3.0)).unwrap().show(), "a3");
        assert!(arithmetic('-', &"a".into(), &n(3.0)).is_none());
        assert!(matches!(arithmetic('-', &Value::Date(10), &Value::Date(4)), Some(Value::Span(6))));
    }
}
