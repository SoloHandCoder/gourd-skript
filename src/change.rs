//! Changing things themselves, not where they are kept: `set block to stone`, `add diamond to player`, `delete entity`.
use crate::run::Run;
use crate::syntax::Mode;
use crate::types::{self, Ty};
use crate::value::{Inv, ItemValue, Value, raw_item};
use gourd_plugin::{Item, Player};
use std::rc::Rc;

/// Does this make sense? Told while the script is loaded.
pub fn can_change(ty: Ty, mode: Mode, new: Option<Ty>) -> bool {
    use types::*;
    if ty == ANY {
        return true;
    }
    let new = new.unwrap_or(ANY);
    match mode {
        Mode::Set => ty.has(BLOCK | LOC) && new.fits(ITEM) || ty.has(SLOT | INV) && new.fits(ITEM),
        // the attacker of an event is any entity, but mostly a player
        Mode::Add => ty.has(INV | PLAYER | ENTITY | SLOT | BLOCK) && new.fits(ITEM | NUM) || ty.has(PLAYER) && new.has(NUM),
        Mode::Remove | Mode::RemoveAll => ty.has(INV | PLAYER | ENTITY | SLOT | BLOCK) && new.fits(ITEM | NUM),
        Mode::Delete | Mode::Reset => ty.has(BLOCK | ENTITY | INV | SLOT | BAR),
    }
}

/// The most an item can stack to doesn't matter to `give`: the server splits it.
pub fn give(p: Player, i: &ItemValue) {
    let i = i.pick();
    if !i.is_empty() {
        // more than an inventory can hold only makes the server slow
        let n = i.amount().min(6400);
        p.give(i.count(n));
    }
}
/// Takes items away; all of them if `amount` is none.
pub fn take(inv: &Inv, what: &ItemValue, amount: Option<i32>) {
    let mut left = amount.unwrap_or(i32::MAX);
    for (n, i) in inv.filled() {
        if left <= 0 {
            break;
        }
        if !what.matches(&i) {
            continue;
        }
        let here = i.amount();
        let used = here.min(left);
        left -= used;
        set_slot(inv, n, if used == here { Item::empty() } else { i.count(here - used) });
    }
}
pub fn set_slot(inv: &Inv, n: usize, i: Item) {
    match inv {
        Inv::Player(p) => {
            if let Some(s) = crate::value::player_slot(n) {
                p.set_item(s, i);
            }
        }
        Inv::Menu(m) => {
            if let Some(s) = m.items.borrow_mut().get_mut(n) {
                *s = i;
            }
            crate::menus::update(m, n);
        }
        Inv::World(c) => c.set_item(n, i),
    }
}
fn add(inv: &Inv, i: &ItemValue) {
    match inv {
        Inv::Player(p) => give(*p, i),
        Inv::World(c) => {
            let i = i.pick();
            let n = i.amount().min(6400);
            c.add(i.count(n));
        }
        Inv::Menu(m) => {
            let free = m.items.borrow().iter().position(Item::is_empty);
            if let Some(n) = free {
                set_slot(inv, n, i.pick());
            }
        }
    }
}
/// Puts a block somewhere; the name can have properties.
pub fn set_block(w: gourd_plugin::World, p: gourd_plugin::BlockPos, i: &ItemValue) {
    let kind = if i.kinds.len() > 1 { i.kinds[crate::host::random(0, i.kinds.len() as i64 - 1) as usize].clone() } else { i.kinds[0].clone() };
    let name = kind.split('[').next().unwrap_or(&kind);
    let name = match name {
        "water_bucket" => "water",
        "lava_bucket" => "lava",
        "redstone" => "redstone_wire",
        n => n,
    };
    if name == "air" || crate::names::exists(gourd_plugin::NameKind::Block, name) {
        w.set_block(p, if name == kind.split('[').next().unwrap_or("") { &*kind } else { name });
    }
}

pub fn change_value(_: &mut Run, v: &Value, mode: Mode, new: &[Value]) {
    let items = || new.iter().filter_map(Value::item);
    let numbers = || new.iter().filter_map(Value::num);
    match (v, mode) {
        (Value::Block(..) | Value::Loc(_), Mode::Set) => {
            if let (Some(l), Some(i)) = (v.location(), items().next()) {
                set_block(l.world, l.pos.block(), &i);
            }
        }
        (Value::Block(w, p, _), Mode::Delete | Mode::Reset) => w.set_block(*p, "air"),
        (Value::Entity(e), Mode::Delete | Mode::Reset) => {
            // players can't be deleted
            if e.as_player().is_none() {
                e.remove();
            }
        }
        (Value::Bar(b), Mode::Delete | Mode::Reset) => b.remove(),
        // `add {-bar} to player`, `add player to {-bar}`
        (Value::Player(p), Mode::Add | Mode::Remove) if new.iter().any(|v| matches!(v, Value::Bar(_))) => {
            for v in new {
                if let Value::Bar(b) = v {
                    if mode == Mode::Add { _ = b.show(*p) } else { b.hide(*p) }
                }
            }
        }
        (Value::Bar(b), Mode::Add | Mode::Remove) => {
            for p in new.iter().filter_map(Value::entity).filter_map(|e| e.as_player()) {
                if mode == Mode::Add { _ = b.show(p) } else { b.hide(p) }
            }
        }
        (Value::Slot(inv, n), _) => {
            let old = inv.get(*n).unwrap_or_else(Item::empty);
            let count = |by: i32| {
                let c = old.amount() + by;
                if c > 0 { old.clone().count(c) } else { Item::empty() }
            };
            let i = match mode {
                Mode::Set => items().next().map(|i| i.pick()),
                Mode::Delete | Mode::Reset => Some(Item::empty()),
                Mode::Add | Mode::Remove | Mode::RemoveAll => {
                    let sign = if mode == Mode::Add { 1 } else { -1 };
                    let n = numbers().map(|n| n as i32).chain(items().filter(|i| old.is_empty() || i.matches(&old)).map(|i| i.item.amount())).sum::<i32>();
                    if old.is_empty() && sign > 0 { items().next().map(|i| i.pick()) } else { Some(count(n * sign)) }
                }
            };
            if let Some(i) = i {
                set_slot(inv, *n, i);
            }
        }
        (Value::Inv(_) | Value::Player(_) | Value::Block(..), _) => {
            let inv = match v {
                Value::Inv(i) => i.clone(),
                Value::Block(w, p, _) => match w.block(*p).container() {
                    Some(c) => Inv::World(c),
                    None => return,
                },
                Value::Player(p) => Inv::Player(*p),
                _ => return,
            };
            match mode {
                Mode::Add => {
                    items().for_each(|i| add(&inv, &i));
                    if let Value::Player(p) = v {
                        numbers().for_each(|n| p.add_xp(n as i32));
                    }
                }
                Mode::Remove => items().for_each(|i| take(&inv, &i, Some(i.item.amount()))),
                Mode::RemoveAll => items().for_each(|i| take(&inv, &i, None)),
                Mode::Set => {
                    clear(&inv);
                    items().enumerate().for_each(|(n, i)| set_slot(&inv, n, i.pick()));
                }
                // `delete player` does nothing, `clear player's inventory` does
                Mode::Delete | Mode::Reset => {
                    if matches!(v, Value::Inv(_)) {
                        clear(&inv);
                    }
                }
            }
        }
        _ => {}
    }
}
pub fn clear(inv: &Inv) {
    match inv {
        Inv::Player(p) => p.clear_inventory(),
        Inv::World(c) => c.clear(),
        Inv::Menu(m) => (0..inv.size()).for_each(|n| {
            let empty = m.items.borrow()[n].is_empty();
            if !empty {
                set_slot(inv, n, Item::empty());
            }
        }),
    }
}
/// An item with this many.
pub fn with_count(i: &ItemValue, n: i32) -> ItemValue {
    let item = if i.item.is_empty() { raw_item(i.id(), n) } else { i.item.clone().count(n) };
    ItemValue { kinds: i.kinds.clone(), item }
}
pub fn rc(i: ItemValue) -> Value {
    Value::Item(Rc::new(i))
}
