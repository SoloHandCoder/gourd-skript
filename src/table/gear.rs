//! More about items (potions, colours, own looks, hidden marks) and helpers for menus and other inventories.
use super::items::{edit, field, raw, room, store};
use crate::change::{clear, rc, set_slot};
use crate::names;
use crate::run::C;
use crate::syntax::{Many, Mode, Table};
use crate::types::*;
use crate::value::{Inv, ItemValue, Value};
use gourd_plugin::{Item, NameKind};
use serde_json::json;

// Numbers of item components. The plugin API has no names for them, so they are written the way the game sends them.
const STACK: u16 = 1;
const MODEL: u16 = 10;
const ATTRIBUTES: u16 = 16;
const MODEL_DATA: u16 = 17;
const TOOLTIP: u16 = 18;
const DYE: u16 = 48;
const POTION: u16 = 54;
/// What the tooltip shows below the name and lore: unbreakable, enchantments, attributes, stored enchantments, dye, potion, trim.
const DETAILS: [u16; 7] = [4, 13, ATTRIBUTES, 46, DYE, POTION, 59];

fn part(i: &Item, id: u16) -> Option<Vec<u8>> {
    let j = serde_json::to_value(i).ok()?;
    let all: Vec<(u16, Vec<u8>)> = serde_json::from_value(j["other"].clone()).ok()?;
    all.into_iter().find(|p| p.0 == id).map(|p| p.1)
}
fn with_part(i: Item, id: u16, data: Option<Vec<u8>>) -> Item {
    let j = serde_json::to_value(&i).unwrap_or_default();
    let mut all: Vec<(u16, Vec<u8>)> = serde_json::from_value(j["other"].clone()).unwrap_or_default();
    all.retain(|p| p.0 != id);
    all.extend(data.map(|d| (id, d)));
    field(i, "other", json!(all))
}
fn varint(out: &mut Vec<u8>, n: i32) {
    let mut n = n as u32;
    while n > 127 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}
fn read_varint(data: &[u8], at: &mut usize) -> Option<i32> {
    let mut n = 0u32;
    for shift in (0..35).step_by(7) {
        let b = *data.get(*at)?;
        *at += 1;
        n |= u32::from(b & 127).checked_shl(shift)?;
        if b < 128 {
            return Some(n as i32);
        }
    }
    None
}
fn text(s: &str) -> Vec<u8> {
    let mut out = vec![];
    varint(&mut out, s.len() as i32);
    out.extend(s.bytes());
    out
}
fn all_with(c: &mut C, f: impl Fn(Item) -> Item) -> Vec<ItemValue> {
    c.items(0).iter().map(|i| edit(i, &f)).collect()
}
/// Changes the items in slots, hands and variables.
fn change(c: &mut C, f: impl Fn(Item) -> Item) {
    for old in raw(c, 0) {
        if let Some(i) = old.item() {
            let new = edit(&i, &f);
            store(c, &old, new);
        }
    }
}
fn title(name: &str) -> String {
    name.split('_').map(|w| if ["of", "the"].contains(&w) { w.to_owned() } else { w[..1].to_uppercase() + &w[1..] }).collect::<Vec<_>>().join(" ")
}

/// One more effect in a potion, arrow or stew. `ticks` is how long it works.
fn with_effect(i: Item, id: i32, level: i32, ticks: i32) -> Item {
    let mut new = vec![];
    varint(&mut new, id);
    varint(&mut new, level - 1);
    varint(&mut new, ticks);
    // not from a beacon, with particles and an icon, nothing below it
    new.extend([0, 1, 1, 0]);
    let old = part(&i, POTION).unwrap_or_else(|| vec![0, 0, 0, 0]);
    let start = || {
        // the potion of the game and an own colour come first
        let mut at = 0;
        for size in [None, Some(4)] {
            let there = *old.get(at)? == 1;
            at += 1;
            match size {
                Some(n) if there => at += n,
                None if there => drop(read_varint(&old, &mut at)?),
                _ => {}
            }
        }
        let from = at;
        let n = read_varint(&old, &mut at)?;
        (at <= old.len()).then_some((from, at, n))
    };
    let Some((from, to, n)) = start() else { return i };
    let mut data = old[..from].to_vec();
    varint(&mut data, n + 1);
    data.extend(new);
    data.extend(&old[to..]);
    with_part(i, POTION, Some(data))
}

fn dye(i: &Item) -> Option<u32> {
    let d = part(i, DYE)?;
    Some(u32::from_be_bytes(d.try_into().ok()?) & 0xFF_FFFF)
}
fn dyed(i: Item, rgb: Option<u32>) -> Item {
    with_part(i, DYE, rgb.map(|c| c.to_be_bytes().to_vec()))
}
fn model_data(i: &Item) -> Option<f32> {
    let d = part(i, MODEL_DATA)?;
    // the first of a list of numbers
    (*d.first()? > 0).then(|| d.get(1..5)?.try_into().ok().map(f32::from_be_bytes))?
}
fn with_model_data(i: Item, n: Option<f32>) -> Item {
    let data = n.map(|n| [&[1], &n.to_be_bytes()[..], &[0, 0, 0]].concat());
    with_part(i, MODEL_DATA, data)
}
/// Which items the attributes of armour, tools and so on count for: hand, off hand or worn.
fn worn_at(id: &str) -> i32 {
    match () {
        () if ["_helmet", "_chestplate", "_leggings", "_boots"].iter().any(|e| id.ends_with(e)) || id == "elytra" => 8,
        () if id == "shield" || id == "totem_of_undying" => 2,
        () => 1,
    }
}
/// Tag, number of the attribute, id of the change, what a player has anyway.
const GIVES: [(&str, i32, &str, f64); 8] = [
    ("damage", 3, "base_attack_damage", 1.0),
    ("speed", 5, "base_attack_speed", 4.0),
    ("toughness", 2, "armor_toughness", 0.0),
    ("armour", 1, "armor", 0.0),
    ("health", 23, "max_health", 0.0),
    ("knockback", 20, "knockback_resistance", 0.0),
    ("reach", 13, "entity_interaction_range", 0.0),
    ("luck", 21, "luck", 0.0),
];
fn with_attribute(i: Item, g: &(&str, i32, &str, f64), n: f64) -> Item {
    let mut new = vec![];
    varint(&mut new, g.1);
    new.extend(text(&format!("minecraft:{}", g.2)));
    new.extend((n - g.3).to_be_bytes());
    // added, and shown as usual
    varint(&mut new, 0);
    varint(&mut new, worn_at(i.kind()));
    varint(&mut new, 0);
    let old = part(&i, ATTRIBUTES).unwrap_or_else(|| vec![0]);
    let mut at = 0;
    let Some(many) = read_varint(&old, &mut at) else { return i };
    let mut data = vec![];
    varint(&mut data, many + 1);
    data.extend(new);
    data.extend(&old[at..]);
    with_part(i, ATTRIBUTES, Some(data))
}

const FOOD: [&str; 40] = [
    "apple", "baked_potato", "beef", "beetroot", "beetroot_soup", "bread", "carrot", "chicken", "chorus_fruit", "cod", "cooked_beef", "cooked_chicken", "cooked_cod",
    "cooked_mutton", "cooked_porkchop", "cooked_rabbit", "cooked_salmon", "cookie", "dried_kelp", "enchanted_golden_apple", "glow_berries", "golden_apple", "golden_carrot",
    "honey_bottle", "melon_slice", "mushroom_stew", "mutton", "poisonous_potato", "porkchop", "potato", "pufferfish", "pumpkin_pie", "rabbit", "rabbit_stew", "rotten_flesh",
    "salmon", "spider_eye", "suspicious_stew", "sweet_berries", "tropical_fish",
];

pub fn rows(t: &mut Table) {
    items(t);
    inventories(t);
}
fn items(t: &mut Table) {
    t.group("Items");
    t.expression(
        &["%items% with [potion] effect %potion effect type% [[of] (level|tier)] [%-number%] [(for|lasting) %-timespan%]"],
        ITEM,
        Many::As(0),
        "A potion, splash potion, lingering potion or tipped arrow with an effect of your choice, for 3 minutes if you don't say how long. Write it several times for several effects. It gets a name if it has none.",
        "give player splash potion with effect speed 2 for 30 seconds",
        |c| {
            let Some(Value::Effect(e)) = c.one(1) else { return vec![] };
            let (level, time) = (c.int(2).unwrap_or(1).clamp(1, 256), c.ticks(3).unwrap_or(3600).max(1) as i32);
            let Some(id) = names::all(NameKind::Effect).iter().position(|n| *n == e) else { return vec![] };
            all_with(c, |i| {
                let i = with_effect(i, id as i32, level, time);
                if i.custom_name().is_some() {
                    return i;
                }
                let name = format!("&f{} of {}", title(i.kind()), title(&e));
                i.name(name)
            })
        },
    );
    t.expression(&["%items% (dyed|painted) %color%", "%color%[-| ]dyed %items%"], ITEM, Many::As(0), "Leather armour, wolf armour or leather horse armour in any colour.", "give player leather chestplate dyed orange", |c| {
        let slot = c.pattern();
        let Some(Value::Color(rgb)) = c.one(1 - slot) else { return vec![] };
        c.items(slot).iter().map(|i| edit(i, |i| dyed(i, Some(rgb)))).collect::<Vec<_>>()
    });
    t.property("dye colo[u]r", "items", COLOR, "The colour of leather armour. Not set if it wasn't dyed.", "set dye color of player's boots to red", |v, _| v.item().and_then(|i| dye(&i.item)).map(Value::Color)).changed(COLOR, |c, mode, new| {
        let rgb = match (mode, new.first()) {
            (Mode::Set, Some(Value::Color(c))) => Some(*c),
            (Mode::Delete | Mode::Reset, _) => None,
            _ => return,
        };
        change(c, |i| dyed(i, rgb));
    });
    t.expression(&["%items% with [custom] model data %number%"], ITEM, Many::As(0), "A number that resource packs use to give an item another look.", "give player stick named \"&bKey\" with custom model data 5", |c| {
        let n = c.num(1).map(|n| n as f32);
        all_with(c, |i| with_model_data(i, n))
    });
    t.property("[custom] model data", "items", NUM, "The number for resource packs. Not set if there is none.", "if custom model data of player's tool is 5:\n    send \"That's the key\"", |v, _| v.item().and_then(|i| model_data(&i.item))).changed(NUM, |c, mode, new| {
        let n = new.first().and_then(Value::num).map(|n| n as f32);
        match mode {
            Mode::Set => change(c, |i| with_model_data(i, n)),
            Mode::Add | Mode::Remove => {
                let by = n.unwrap_or(0.0) * if mode == Mode::Add { 1.0 } else { -1.0 };
                change(c, |i| {
                    let old = model_data(&i).unwrap_or(0.0);
                    with_model_data(i, Some(old + by))
                });
            }
            Mode::Delete | Mode::Reset => change(c, |i| with_model_data(i, None)),
            Mode::RemoveAll => {}
        }
    });
    t.expression(&["%items% that look[s] like %item%", "%items% with [item] model %text%"], ITEM, Many::As(0), "It works as before but looks like another item, or like a model of a resource pack.", "give player stick named \"&cFake\" that looks like diamond sword", |c| {
        let model = if c.pattern() == 0 { c.item(1).map(|i| i.id().to_owned()) } else { c.text(1).map(|t| t.trim().to_lowercase().replace(' ', "_")) };
        let fine = |m: &String| !m.is_empty() && m.len() < 200 && m.chars().all(|c| c.is_ascii_alphanumeric() || "_-./:".contains(c));
        let Some(model) = model.filter(fine) else { return vec![] };
        let model = if model.contains(':') { model } else { format!("minecraft:{model}") };
        all_with(c, |i| with_part(i, MODEL, Some(text(&model))))
    });
    t.expression(&["%items% with [a] max[imum] stack size [of] %number%"], ITEM, Many::As(0), "How many of it fit into one slot, 1 to 99.", "give player 16 ender pearls with max stack size 64", |c| {
        let n = c.int(1).unwrap_or(64).clamp(1, 99);
        all_with(c, |i| {
            // what can wear out can't be stacked
            if i.max_durability() > 0 {
                return i;
            }
            with_part(i, STACK, Some(vec![n as u8]))
        })
    });
    t.expression(&["%items% (without|with (hidden|no)) tooltip", "%items% (without|with (hidden|no)) details"], ITEM, Many::As(0), "Without a tooltip nothing appears when the mouse is over it, good for the background of menus. Without details only the name and lore are shown, but no enchantments, damage and so on.", "set slot 0 of {_menu} to gray stained glass pane without tooltip", |c| {
        let all = c.pattern() == 0;
        all_with(c, |i| {
            let mut data = vec![1, u8::from(all)];
            let hide: &[u16] = if all { &[] } else { &DETAILS };
            varint(&mut data, hide.len() as i32);
            hide.iter().for_each(|h| varint(&mut data, i32::from(*h)));
            with_part(i, TOOLTIP, Some(data))
        })
    });
    t.expression(
        &["%items% with %number% (damage:attack damage|speed:attack speed|toughness:armo[u]r toughness|armour:armo[u]r|health:[max[imum]] health|knockback:knockback resistance|reach:reach|luck:luck)"],
        ITEM,
        Many::As(0),
        "What an item gives to someone who holds or wears it, as the game shows it: 2 health is one heart, and 4 attack speed is what a hand has. The item loses what it gave by itself, so name everything it should have.",
        "give player diamond sword with 20 attack damage with 1.6 attack speed",
        |c| {
            let Some(g) = GIVES.iter().find(|g| c.tag(g.0)) else { return vec![] };
            let n = c.num(1).unwrap_or(0.0);
            all_with(c, |i| with_attribute(i, g, n))
        },
    );
    t.expression(&["%items% marked (as|with) %text%"], ITEM, Many::As(0), "Puts a hidden mark on an item. Players can't see or fake it, so it is the best way to know the items of your scripts again.", "give player blaze rod named \"&6Fire wand\" marked as \"fire wand\"", |c| {
        let m = c.text(1).unwrap_or_else(|| "".into());
        all_with(c, |i| i.tag(&m))
    });
    t.property("[hidden] mark", "items", TEXT, "The hidden mark of an item. Not set if it has none.", "set mark of player's tool to \"soulbound\"", |v, _| v.item().and_then(|i| i.item.get_tag().map(str::to_owned))).changed(TEXT, |c, mode, new| {
        let mark = match mode {
            Mode::Set => new.first().map(Value::show),
            Mode::Delete | Mode::Reset => None,
            _ => return,
        };
        change(c, |i| field(i, "tag", json!(mark)));
    });
    t.check(&["%items% {is} marked (as|with) %texts%"], "Has the item this hidden mark?", "on right click:\n    if player's tool is marked as \"fire wand\":\n        make player shoot a small fireball", |v, c| {
        let mark = v.item().and_then(|i| i.item.get_tag().map(str::to_owned));
        mark.is_some_and(|m| c.texts(1).iter().any(|t| **t == *m))
    });
    t.check(&["%items% {is} (edible|food)"], "Can players eat it?", "if player's tool is edible:\n    send \"Yummy\"", |v, _| v.item().is_some_and(|i| FOOD.contains(&i.id())));
}

fn invs(c: &mut C, slot: usize) -> Vec<Inv> {
    c.vals(slot).iter().filter_map(|v| if let Some(Value::Inv(i)) = v.to(INV) { Some(i) } else { None }).collect()
}
/// Slots of the outer edge.
fn border(size: usize) -> Vec<usize> {
    (0..size).filter(|n| n % 9 == 0 || n % 9 == 8 || *n < 9 || n + 9 >= size).collect()
}
fn free(i: &Inv) -> Vec<usize> {
    let filled = i.filled();
    (0..room(i)).filter(|n| !filled.iter().any(|f| f.0 == *n)).collect()
}
/// Puts something into the slots from `from` on and gives back what doesn't fit.
fn put(inv: &Inv, from: usize, i: &Item) -> i32 {
    let (mut left, max) = (i.amount(), i.max_stack().max(1));
    let one = i.clone().count(1);
    let filled = inv.filled();
    for (n, there) in filled.iter().filter(|f| (from..room(inv)).contains(&f.0)) {
        let more = (max - there.amount()).min(left);
        if more > 0 && there.clone().count(1) == one {
            set_slot(inv, *n, there.clone().count(there.amount() + more));
            left -= more;
        }
    }
    for n in (from..room(inv)).filter(|n| !filled.iter().any(|f| f.0 == *n)) {
        if left <= 0 {
            break;
        }
        set_slot(inv, n, i.clone().count(left.min(max)));
        left -= left.min(max);
    }
    left
}
fn inventories(t: &mut Table) {
    t.group("Inventories and menus");
    t.expression(&["[(all [[of] the]|the)] (border|empty:(empty|free)) slots (of|in) %inventory/player%"], SLOT, Many::Many, "The slots around the edge of a menu, or all that have no item.", "set border slots of {_menu} to black stained glass pane named \" \"", |c| {
        let Some(i) = c.inventory(0) else { return vec![] };
        let all = if c.tag("empty") { free(&i) } else { border(i.size()) };
        all.into_iter().map(|n| Value::Slot(i.clone(), n)).collect()
    });
    t.expression(&["[(all [[of] the]|the)] slots (of|in) (row|col:column) %number% (of|in) %inventory/player%"], SLOT, Many::Many, "One row or column of a menu. The first is 1.", "set slots of row 3 of {_menu} to lime stained glass pane", |c| {
        let (Some(n), Some(i)) = (c.int(0), c.inventory(1)) else { return vec![] };
        let (n, col) = (n - 1, c.tag("col"));
        (0..i.size()).filter(|s| (if col { s % 9 } else { s / 9 }) as i32 == n).map(|n| Value::Slot(i.clone(), n)).collect::<Vec<_>>()
    });
    t.effect(&["fill [the] (empty|free) slots (of|in) %inventories% with %item%", "fill [the] (all:rest|border:border) of %inventories% with %item%", "fill all:%inventories% with %item%"], "Puts the same item into many slots at once: those that are empty, those around the edge, or all.", "fill the border of {_menu} with gray stained glass pane named \" \"", |c| {
        let i = c.item(1)?;
        for inv in invs(c, 0) {
            let slots = if c.tag("border") { border(inv.size()) } else if c.pattern() == 2 { (0..room(&inv)).collect() } else { free(&inv) };
            slots.into_iter().for_each(|n| set_slot(&inv, n, i.pick()));
        }
        Some(())
    });
    t.effect(&["tidy [up] %inventories/players%"], "Sorts the items by their kind and puts those together that stack. A player's hotbar, armour and off hand stay as they are.", "tidy up player's inventory", |c| {
        for inv in invs(c, 0) {
            let from = if matches!(inv, Inv::Player(_)) { 9 } else { 0 };
            let mut all: Vec<_> = inv.filled().into_iter().filter(|f| (from..room(&inv)).contains(&f.0)).collect();
            all.iter().for_each(|f| set_slot(&inv, f.0, Item::empty()));
            all.sort_by(|a, b| a.1.kind().cmp(b.1.kind()).then(b.1.amount().cmp(&a.1.amount())));
            for f in &all {
                put(&inv, from, &f.1);
            }
        }
    });
    t.effect(&["(move|transfer) [all] [the] items (from|of|in) %inventory/player% [in]to %inventory/player%"], "Moves everything that fits; the rest stays where it is.", "move all items from player's inventory to player's ender chest", |c| {
        let (from, to) = (c.inventory(0)?, c.inventory(1)?);
        if from.same(&to) {
            return None;
        }
        for (n, i) in from.filled() {
            let left = put(&to, 0, &i);
            if left < i.amount() {
                set_slot(&from, n, if left > 0 { i.count(left) } else { Item::empty() });
            }
        }
        Some(())
    });
    t.effect(&["replace [all] [the] %items% (in|of) %inventory/player% with %item%"], "Changes all items of a kind, each stack keeps its size.", "replace all dirt in player's inventory with diamond", |c| {
        let (what, inv, to) = (c.items(0), c.inventory(1)?, c.item(2)?);
        for (n, i) in inv.filled() {
            if what.iter().any(|w| w.matches(&i)) {
                set_slot(&inv, n, to.pick().count(i.amount()));
            }
        }
        Some(())
    });
    t.check(&["%inventories/players% {is} full"], "Is there no empty slot left? Armour and the off hand don't count.", "if player's inventory is full:\n    send \"&cNo room!\"", |v, _| matches!(v.to(INV), Some(Value::Inv(i)) if free(&i).is_empty()));
    t.effect(&["(save|remember) [the] inventory of %player% (as|in) %objects%", "(save|remember) %player%'[s] inventory (as|in) %objects%"], "Keeps everything a player carries in a list variable, with armour and off hand, to bring it back later.", "save player's inventory in {inventories::%player%::*}", |c| {
        let (inv, to) = (c.inventory(0)?, c.expr(1)?);
        let crate::run::Expr::Var(list) = &*to else { return None };
        c.run.change_to(Mode::Delete, &to, Default::default(), false);
        for (n, i) in inv.filled() {
            c.run.set_in_list(list, &n.to_string(), rc(ItemValue::new(i)));
        }
        Some(())
    });
    t.effect(&["(restore|load) [the] inventory of %player% from %objects%", "(restore|load) %player%'[s] inventory from %objects%"], "Gives back what was saved with `save inventory`. What the player carries now is lost.", "restore player's inventory from {inventories::%player%::*}", |c| {
        let (inv, from) = (c.inventory(0)?, c.expr(1)?);
        clear(&inv);
        for (n, v) in c.run.pairs_of(&from) {
            if let (Ok(n), Some(i)) = (n.parse(), v.item()) {
                set_slot(&inv, n, i.item.clone());
            }
        }
        Some(())
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gourd_data::id_of;
    #[test]
    fn numbers_of_the_game() {
        let is = |n: u16, name| assert_eq!(id_of("data_component_type", name), Some(n), "{name}");
        is(STACK, "max_stack_size");
        is(MODEL, "item_model");
        is(ATTRIBUTES, "attribute_modifiers");
        is(MODEL_DATA, "custom_model_data");
        is(TOOLTIP, "tooltip_display");
        is(DYE, "dyed_color");
        is(POTION, "potion_contents");
        let details = ["unbreakable", "enchantments", "attribute_modifiers", "stored_enchantments", "dyed_color", "potion_contents", "trim"];
        details.iter().zip(DETAILS).for_each(|(name, n)| is(n, name));
        for (_, n, name, _) in GIVES {
            assert_eq!(id_of("attribute", name.trim_start_matches("base_")), Some(n as u16), "{name}");
        }
    }
    #[test]
    fn food() {
        // what the game has, without the fish in buckets
        let all: Vec<&str> = gourd_data::registry("item").iter().copied().filter(|n| gourd_data::item_components(id_of("item", n).unwrap())["food"].is_object() && !n.ends_with("_bucket")).collect();
        assert_eq!(all.iter().filter(|n| !FOOD.contains(n)).collect::<Vec<_>>(), Vec::<&&str>::new());
        assert!(FOOD.iter().all(|f| all.contains(f)));
    }
    #[test]
    fn effects_add_up() {
        let i = with_effect(with_effect(crate::value::raw_item("potion", 1), 0, 2, 600), 4, 1, 100);
        assert_eq!(part(&i, POTION).unwrap(), [0, 0, 2, 4, 0, 100, 0, 1, 1, 0, 0, 1, 0xD8, 4, 0, 1, 1, 0, 0]);
        let i = with_model_data(crate::value::raw_item("stick", 1), Some(5.0));
        assert_eq!(model_data(&i), Some(5.0));
        assert_eq!(part(&with_model_data(i, None), MODEL_DATA), None);
    }
    #[test]
    fn edges() {
        assert_eq!(border(27), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26]);
        assert_eq!(border(54).len(), 26);
    }
}
