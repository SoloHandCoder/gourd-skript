//! Groups of items, blocks and mobs: those of the game and those that scripts make.
use crate::names;
use crate::types;
use crate::value::{ItemValue, Value};
use gourd_plugin::NameKind;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub const KINDS: [(&str, NameKind); 3] = [("item", NameKind::Item), ("block", NameKind::Block), ("entity", NameKind::Entity)];
type Names = Rc<[Rc<str>]>;
thread_local! {
    /// What scripts registered, by kind and name without `skript:`.
    static OWN: RefCell<HashMap<(&'static str, String), Names>> = RefCell::default();
    /// The game's own never change.
    static GAME: RefCell<HashMap<(&'static str, String), Names>> = RefCell::default();
    static LISTS: RefCell<HashMap<&'static str, Names>> = RefCell::default();
}
#[cfg(not(test))]
fn tags(k: NameKind) -> Vec<String> {
    gourd_plugin::registry(&format!("tag/{}", names::registry_of(k)))
}
#[cfg(not(test))]
fn tag_contents(k: NameKind, name: &str) -> Vec<String> {
    gourd_plugin::tag(names::registry_of(k), name)
}
#[cfg(test)]
fn tags(k: NameKind) -> Vec<String> {
    gourd_data::TAGS.get(names::registry_of(k)).map_or(vec![], |t| t.keys().map(|n| n.to_string()).collect())
}
#[cfg(test)]
fn tag_contents(k: NameKind, name: &str) -> Vec<String> {
    let reg = names::registry_of(k);
    gourd_data::tag(reg, name).iter().map(|id| gourd_data::registry(reg)[*id as usize].to_string()).collect()
}

/// Where tags come from: the game, scripts, or both.
#[derive(Clone, Copy, PartialEq)]
pub enum Origin {
    Any,
    Game,
    Script,
}
/// All tags of a kind in the game.
fn game(kind: (&'static str, NameKind)) -> Names {
    LISTS.with_borrow_mut(|l| {
        let list = l.entry(kind.0).or_insert_with(|| {
            let mut all: Vec<Rc<str>> = tags(kind.1).into_iter().map(Into::into).collect();
            all.sort();
            all.into()
        });
        list.clone()
    })
}
/// A tag as a value: the word is `item minecraft:logs`.
fn value(kind: &str, space: &str, name: &str) -> Value {
    Value::Word(types::TAG, format!("{kind} {space}:{name}").into())
}
/// The names of what is in it.
pub fn contents(tag: &str) -> Names {
    let empty = || Rc::new([]) as Names;
    let Some((kind, key)) = tag.split_once(' ') else { return empty() };
    let Some(kind) = KINDS.into_iter().find(|k| k.0 == kind) else { return empty() };
    match key.split_once(':') {
        Some(("skript", name)) => OWN.with_borrow(|o| o.get(&(kind.0, name.to_owned())).cloned()).unwrap_or_else(empty),
        Some((_, name)) => GAME.with_borrow_mut(|g| {
            let list = g.entry((kind.0, name.to_owned())).or_insert_with(|| {
                if game(kind).iter().any(|t| **t == *name) { tag_contents(kind.1, name).into_iter().map(Into::into).collect() } else { empty() }
            });
            list.clone()
        }),
        None => empty(),
    }
}
/// The contents as items or kinds of mobs.
pub fn values(tag: &str) -> Vec<Value> {
    let entity = tag.starts_with("entity ");
    contents(tag).iter().map(|n| if entity { Value::Kind(n.clone()) } else { Value::Item(Rc::new(ItemValue::of(n))) }).collect()
}
/// Finds a tag by its name, with or without what it belongs to in front.
pub fn find(name: &str, only: Option<&str>, origin: Origin) -> Option<Value> {
    let name = name.trim().trim_start_matches('#').to_lowercase();
    let (space, name) = name.split_once(':').map_or((None, &*name), |(s, n)| (Some(s), n));
    let kinds = || KINDS.into_iter().filter(|k| only.is_none_or(|o| o == k.0));
    if origin != Origin::Script && space.is_none_or(|s| s == "minecraft") {
        if let Some(k) = kinds().find(|k| game(*k).iter().any(|t| **t == *name)) {
            return Some(value(k.0, "minecraft", name));
        }
    }
    if origin != Origin::Game && space.is_none_or(|s| s == "skript") {
        let k = OWN.with_borrow(|o| kinds().find(|k| o.contains_key(&(k.0, name.to_owned()))))?;
        return Some(value(k.0, "skript", name));
    }
    None
}
pub fn all(only: Option<&str>, origin: Origin) -> Vec<Value> {
    let mut out = vec![];
    for k in KINDS.into_iter().filter(|k| only.is_none_or(|o| o == k.0)) {
        if origin != Origin::Script {
            out.extend(game(k).iter().map(|t| value(k.0, "minecraft", t)));
        }
        if origin != Origin::Game {
            let mut own: Vec<String> = OWN.with_borrow(|o| o.keys().filter(|t| t.0 == k.0).map(|t| t.1.clone()).collect());
            own.sort();
            out.extend(own.iter().map(|t| value(k.0, "skript", t)));
        }
    }
    out
}
/// Is this item, block or mob in the tag?
pub fn has(tag: &str, v: &Value) -> bool {
    let list = contents(tag);
    let is = |n: &str| list.iter().any(|l| **l == *n);
    match v {
        Value::Kind(k) => is(k),
        Value::Player(_) => tag.starts_with("entity ") && is("player"),
        Value::Entity(e) => tag.starts_with("entity ") && is(&e.kind()),
        // an item of a script can mean several kinds
        v => !tag.starts_with("entity ") && v.item().is_some_and(|i| i.kinds.iter().any(|k| is(k.split('[').next().unwrap_or(k)))),
    }
}
/// Makes a tag, or changes it if a script made it before.
pub fn register(kind: &str, name: &str, what: &[Value]) -> bool {
    let name = name.trim().to_lowercase();
    let name = name.strip_prefix("skript:").unwrap_or(&name);
    let ok = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c));
    let Some(k) = KINDS.into_iter().find(|k| k.0 == kind).filter(|_| ok) else { return false };
    let mut list: Vec<Rc<str>> = vec![];
    for v in what {
        match v {
            Value::Kind(n) if kind == "entity" => list.extend(names::all(NameKind::Entity).into_iter().filter(|e| names::entity_is(e, n))),
            Value::Entity(e) if kind == "entity" => list.push(e.kind().as_str().into()),
            v if kind != "entity" => list.extend(v.item().iter().flat_map(|i| i.kinds.iter()).map(|k| k.split('[').next().unwrap_or(k).into())),
            _ => {}
        }
    }
    list.sort();
    list.dedup();
    OWN.with_borrow_mut(|o| {
        if o.len() < 5000 {
            o.insert((k.0, name.to_owned()), list.into());
        }
    });
    true
}
