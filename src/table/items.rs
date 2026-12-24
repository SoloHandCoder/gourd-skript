//! Items, inventories and chest menus.
use crate::change;
use crate::menus;
use crate::run::{C, last, set_last};
use crate::syntax::{Many, Mode, Table};
use crate::text::{from_game, out, uncolored};
use crate::types::*;
use crate::value::{Inv, ItemValue, Value, enchantments, with_enchantments};
use crate::tags::{self, Origin};
use gourd_plugin::Item;
use serde_json::json;

/// The same item with something changed.
fn edit(i: &ItemValue, f: impl FnOnce(Item) -> Item) -> ItemValue {
    ItemValue { kinds: i.kinds.clone(), item: f(i.item.clone()) }
}
fn field(i: Item, name: &str, v: serde_json::Value) -> Item {
    let mut j = serde_json::to_value(&i).unwrap_or_default();
    j[name] = v;
    serde_json::from_value(j).unwrap_or(i)
}
/// Changes the item in a slot or variable: the property was asked from `v`.
fn store(c: &mut C, v: &Value, new: ItemValue) {
    store_in(c, 0, v, new);
}
fn store_in(c: &mut C, slot: usize, v: &Value, new: ItemValue) {
    if let Value::Slot(inv, n) = v {
        return change::set_slot(inv, *n, new.item);
    }
    // `set name of {_item} to ...` changes what is in the variable
    if let Some(e) = c.expr(slot) {
        if matches!(&*e, crate::run::Expr::Var(_)) {
            c.run.change_to(Mode::Set, &e, [change::rc(new)].into_iter().collect(), true);
        } else if let Some(Value::Slot(inv, n)) = c.run.one(&e) {
            change::set_slot(&inv, n, new.item);
        }
    }
}
/// Items as they are, with slots kept so that they can be changed.
fn raw(c: &mut C, slot: usize) -> Vec<Value> {
    let e = c.expr(slot);
    e.map(|e| c.run.eval(&e).into_vec()).unwrap_or_default()
}

pub fn rows(t: &mut Table) {
    t.group("Items");
    t.note(&["5 diamonds", "a diamond sword of sharpness 5", "any sword", "oak stairs[facing=east]"], "Items and blocks are written as people say them. A word that several items end with, such as `sword` or `log`, means all of them. Details of blocks go into brackets.", "give player diamond sword of sharpness 5 and unbreaking 3");
    t.expression(&["%items% (named|with name[s]|with [the] display name) %text%"], ITEM, Many::As(0), "An item with an own name.", "give player stick named \"&dMagic wand\"", |c| {
        let name = c.say(1).unwrap_or_default();
        c.items(0).iter().map(|i| edit(i, |i| i.name(&name))).collect::<Vec<_>>()
    });
    t.expression(&["%items% with [(a|the)] lore %texts%"], ITEM, Many::As(0), "An item with text below its name. Several texts are several lines, `||` starts a new line too.", "give player stick named \"&dWand\" with lore \"&7Right click\" and \"&7to use\"", |c| {
        let lore: Vec<String> = c.texts(1).iter().flat_map(|l| l.split("||").flat_map(|l| l.split('\n')).map(out).collect::<Vec<_>>()).collect();
        c.items(0).iter().map(|i| edit(i, |i| i.lore(&lore))).collect::<Vec<_>>()
    });
    t.expression(&["%items% of %enchantments%", "%items% enchanted with %enchantments%"], ITEM, Many::As(0), "An item with enchantments.", "give player bow enchanted with {_ench} and infinity 1", |c| {
        let all: Vec<_> = c.vals(1).iter().filter_map(|e| if let Value::Ench(n, l) = e { Some((n.clone(), (*l).max(1))) } else { None }).collect();
        c.items(0).iter().map(|i| edit(i, |i| with_enchantments(&i, &all))).collect::<Vec<_>>()
    });
    t.expression(&["%number% [of] %item%"], ITEM, Many::One, "A number of an item.", "give player {_n} of diamond", |c| {
        let (n, i) = (c.int(0)?, c.item(1)?);
        Some(change::with_count(&i, n))
    });
    t.expression(&["[an] unbreakable %items%"], ITEM, Many::As(0), "An item that never breaks.", "give player unbreakable diamond pickaxe", |c| c.items(0).iter().map(|i| edit(i, |i| i.unbreakable())).collect::<Vec<_>>());
    t.expression(&["(glowing|shiny) %items%", "%items% with [enchant[ment]] glint"], ITEM, Many::As(0), "An item that shimmers as if enchanted.", "give player glowing stick", |c| c.items(0).iter().map(|i| edit(i, |i| i.glow())).collect::<Vec<_>>());
    t.expression(&["%items% with (damage|data) [value] %number%", "%items% damaged by %number%"], ITEM, Many::As(0), "An item that was used already.", "give player iron pickaxe damaged by 100", |c| {
        let n = c.int(1).unwrap_or(0).max(0);
        c.items(0).iter().map(|i| edit(i, |i| i.damage(n))).collect::<Vec<_>>()
    });
    t.expression(&["(skull|head) of %players/texts%", "%players%'[s] (skull|head)", "player (skull|head) of %players/texts%"], ITEM, Many::As(0), "The head of a player.", "give player skull of player", |c| {
        c.vals(0).iter().filter_map(crate::server::head).collect::<Vec<_>>()
    });
    t.expression(&["[a] [plain|unmodified] %items% without (name|lore|enchantments|anything)"], ITEM, Many::As(0), "Only the kind of the item.", "give player player's tool without anything", |c| c.items(0).iter().map(|i| ItemValue::of(i.id())).collect::<Vec<_>>());
    t.expression(&["[the] name[s] of %items/inventories/players/entities/worlds%", "%items/inventories/players/entities/worlds%'[s] name[s]", "[the] (display|custom)[ ]name[s] of %items/inventories%", "%items/inventories%'[s] (display|custom)[ ]name[s]"], TEXT, Many::As(0), "The name of an item, a player, a menu or a mob. Empty for items without an own name.", "if name of player's tool is \"&dMagic wand\":\n    send \"Whoosh\"", |c| {
        raw(c, 0).iter().filter_map(name_of).collect::<Vec<_>>()
    })
    .settable(TEXT, |v, new, c| {
        let name = new.map(Value::show);
        match v {
            Value::Entity(e) => e.set_name(name.map(|n| out(&n)).unwrap_or_default()),
            Value::Player(p) => crate::server::set_shown_name(*p, name),
            Value::Inv(Inv::Menu(m)) => {
                *m.title.borrow_mut() = name.unwrap_or_else(|| "".into());
                let viewers = m.viewers.borrow().clone();
                viewers.into_iter().for_each(|p| menus::open(m, p));
            }
            v => {
                for old in raw(c, 0) {
                    if let Some(i) = old.item() {
                        let new = edit(&i, |i| field(i, "name", name.as_ref().map_or(json!(null), |n| json!(out(n)))));
                        store(c, &old, new);
                    }
                }
                let _ = v;
            }
        }
    });
    t.expression(&["[the] lore of %items%", "%items%'[s] lore"], TEXT, Many::Many, "The text below the name of an item, line by line.", "set lore of player's tool to \"&7Old\" and \"&7and rusty\"", |c| {
        c.items(0).iter().flat_map(|i| i.item.lore_lines().iter().map(|l| from_game(l)).collect::<Vec<_>>()).collect::<Vec<_>>()
    })
    .changed(TEXT, |c, mode, new| {
        let lines: Vec<String> = new.iter().flat_map(|v| v.show().split("||").flat_map(|l| l.split('\n')).map(out).collect::<Vec<_>>()).collect();
        for v in raw(c, 0) {
            let Some(i) = v.item() else { continue };
            let mut lore = if matches!(mode, Mode::Set | Mode::Delete | Mode::Reset) { vec![] } else { i.item.lore_lines().to_vec() };
            match mode {
                Mode::Set | Mode::Add => lore.extend(lines.iter().cloned()),
                _ => lore.retain(|l| !lines.contains(l)),
            }
            let new = edit(&i, |i| i.lore(lore));
            store(c, &v, new);
        }
    });
    t.expression(&["[the] line %number% of [the] lore of %item%", "[the] line %number% of %item%'[s] lore", "[the] %number%(st|nd|rd|th) line of [the] lore of %item%"], TEXT, Many::One, "One line of the lore, the first is 1.", "send line 1 of lore of player's tool", |c| {
        let n = c.int(0)?.checked_sub(1)?;
        c.item(1)?.item.lore_lines().get(usize::try_from(n).ok()?).map(|l| from_game(l))
    })
    .changed(TEXT, |c, mode, new| {
        let Some(n) = c.int(0).and_then(|n| usize::try_from(n - 1).ok()).filter(|n| *n < 100) else { return };
        for v in raw(c, 1) {
            let Some(i) = v.item() else { continue };
            let mut lore = i.item.lore_lines().to_vec();
            match new.first() {
                Some(t) if mode == Mode::Set => {
                    lore.resize(lore.len().max(n + 1), String::new());
                    lore[n] = out(&t.show());
                }
                _ if n < lore.len() => drop(lore.remove(n)),
                _ => {}
            }
            let new = edit(&i, |i| i.lore(lore));
            store_in(c, 1, &v, new);
        }
    });
    t.expression(&["[the] (item|stack) (amount|size|number) of %items%", "%items%'[s] [item] (amount|stack size)"], NUM, Many::As(0), "How many are in the stack.", "set item amount of player's tool to 5", |c| c.items(0).iter().map(|i| i.item.amount()).collect::<Vec<_>>()).changed(NUM, |c, mode, new| {
        let n = new.first().and_then(Value::num).unwrap_or(1.0) as i32;
        for v in raw(c, 0) {
            let Some(i) = v.item() else { continue };
            let n = match mode {
                Mode::Add => i.item.amount() + n,
                Mode::Remove | Mode::RemoveAll => i.item.amount() - n,
                Mode::Delete => 0,
                _ => n,
            };
            store(c, &v, change::with_count(&i, n.max(0)));
        }
    });
    t.expression(&["[the] (type|material|id) of %items%", "%items%'[s] (type|material|id)"], ITEM, Many::As(0), "Only the kind of an item or block, without name and number.", "if type of player's tool is diamond:\n    send \"Diamonds\"", |c| c.items(0).iter().map(|i| ItemValue::of(i.id())).collect::<Vec<_>>());
    t.expression(&["[the] enchantments of %items%", "%items%'[s] enchantments"], ENCH, Many::Many, "All enchantments of an item.", "loop enchantments of player's tool:\n    send \"%loop-value%\"", |c| c.items(0).iter().flat_map(|i| i.enchantments()).map(|(n, l)| Value::Ench(n, l)).collect::<Vec<_>>());
    t.expression(&["[the] [enchant[ment]] level of %enchantment% (on|of) %items%", "[the] %*enchantment% [enchant[ment]] level (on|of) %items%", "%items%'[s] %*enchantment% [enchant[ment]] level"], NUM, Many::One, "How strong an enchantment is; 0 if it isn't there.", "send sharpness level of player's tool", |c| {
        let (e, i) = if c.pattern() == 2 { (1, 0) } else { (0, 1) };
        let (Some(Value::Ench(n, _)), Some(i)) = (c.one(e), c.item(i)) else { return None };
        Some(enchantments(&i.item).iter().find(|x| x.0 == n).map_or(0, |x| x.1))
    });
    t.effect(&["enchant %items% with %enchantments%"], "Adds enchantments to an item in a slot or variable.", "enchant player's tool with sharpness 5", |c| {
        let add = c.vals(1);
        for v in raw(c, 0) {
            let Some(i) = v.item() else { continue };
            let mut all = i.enchantments();
            for e in &add {
                if let Value::Ench(n, l) = e {
                    all.retain(|x| x.0 != *n);
                    all.push((n.clone(), (*l).max(1)));
                }
            }
            let new = edit(&i, |i| with_enchantments(&i, &all));
            store(c, &v, new);
        }
    });
    t.effect(&["disenchant %items%"], "Removes all enchantments.", "disenchant player's tool", |c| {
        for v in raw(c, 0) {
            if let Some(i) = v.item() {
                let new = edit(&i, |i| with_enchantments(&i, &[]));
                store(c, &v, new);
            }
        }
    });
    t.effect(&["(repair|mend) %items%"], "Makes an item new again.", "repair player's tool", |c| {
        for v in raw(c, 0) {
            if let Some(i) = v.item() {
                let new = edit(&i, |i| i.damage(0));
                store(c, &v, new);
            }
        }
    });
    t.effect(&["make %items% unbreakable"], "The item never breaks.", "make player's tool unbreakable", |c| {
        for v in raw(c, 0) {
            if let Some(i) = v.item() {
                let new = edit(&i, |i| i.unbreakable());
                store(c, &v, new);
            }
        }
    });
    t.expression(&["[the] (damage|used durability) [value] of %items%", "%items%'[s] (damage|used durability) [value]"], NUM, Many::As(0), "How much of the durability is used up.", "send damage of player's tool", |c| c.items(0).iter().map(|i| i.item.used_durability()).collect::<Vec<_>>()).changed(NUM, |c, mode, new| {
        let n = new.first().and_then(Value::num).unwrap_or(0.0) as i32;
        for v in raw(c, 0) {
            let Some(i) = v.item() else { continue };
            let n = match mode {
                Mode::Add => i.item.used_durability() + n,
                Mode::Remove | Mode::RemoveAll => i.item.used_durability() - n,
                _ => n,
            };
            let new = edit(&i, |i| i.damage(n.max(0)));
            store(c, &v, new);
        }
    });
    t.effect(&["damage %items% by %number%", "(repair|mend) %items% [by %-number%]"], "Uses up a tool, or makes it new again.", "damage player's tool by 5\nrepair player's tool", |c| {
        let (n, repair) = (c.int(1), c.pattern() == 1);
        for v in raw(c, 0) {
            let Some(i) = v.item() else { continue };
            let old = i.item.used_durability();
            let new = if repair { n.map_or(0, |n| old.saturating_sub(n)) } else { old.saturating_add(n.unwrap_or(1)) };
            let new = edit(&i, |i| i.damage(new.max(0)));
            store(c, &v, new);
        }
    });
    t.check(&["%items% {is} enchanted [with %-enchantments%]"], "Does it have enchantments?", "if player's tool is enchanted with sharpness:\n    send \"Ouch\"", |v, c| {
        let have = v.item().map(|i| i.enchantments()).unwrap_or_default();
        let want = c.vals(1);
        if want.is_empty() { !have.is_empty() } else { want.iter().all(|w| matches!(w, Value::Ench(n, l) if have.iter().any(|h| h.0 == *n && h.1 >= *l))) }
    });
    t.check(&["%items% {is} (named|called) %texts%"], "Does it have this name? Colours don't count.", "if player's tool is named \"&dMagic wand\":\n    send \"Abracadabra\"", |v, c| {
        let Some(i) = v.item() else { return false };
        let Some(name) = i.item.custom_name().map(|n| uncolored(&from_game(n))) else { return false };
        c.texts(1).iter().any(|t| uncolored(&crate::text::format(t)).eq_ignore_ascii_case(&name))
    });
    t.check(&["%items% {is} [a] block[s]"], "Can it be placed?", "if player's tool is a block:\n    send \"Build!\"", |v, _| v.item().is_some_and(|i| crate::names::exists(gourd_plugin::NameKind::Block, i.id())));
    t.expression(&["[(all [[of] the]|the|every)] item[s] of type[s] %items%"], ITEM, Many::Many, "Every single kind of a group.", "loop items of type wool:\n    give player loop-value", |c| {
        c.items(0).iter().flat_map(|i| i.kinds.iter().map(|k| ItemValue::of(k)).collect::<Vec<_>>()).collect::<Vec<_>>()
    });

    t.property("max[imum] (durability|damage)", "items", NUM, "How much use an item lasts, 0 if it never breaks.", "send \"%max durability of player's tool%\"", |v, _| v.item().map(|i| i.item.max_durability()));
    t.property("[remaining] durability", "items", NUM, "How much use is left in an item.", "if durability of player's tool < 10:\n    send \"Careful!\"", |v, _| v.item().map(|i| i.item.max_durability() - i.item.used_durability())).settable(NUM, |v, new, c| {
        let Some(i) = v.item() else { return };
        let max = i.item.max_durability();
        let n = new.and_then(Value::num).map_or(max, |n| n as i32).clamp(0, max);
        for old in raw(c, 0) {
            if let Some(i) = old.item().filter(|x| x.item == i.item) {
                store(c, &old, edit(&i, |i| i.damage(max - n)));
            }
        }
    });
    t.property("max[imum] stack[( |-)size]", "items", NUM, "How many of an item fit in a slot.", "send \"%max stack size of egg%\"", |v, _| v.item().map(|i| i.item.max_stack()));
    t.check(&["%items% {is} stackable"], "Do several fit in one slot?", "if player's tool is stackable:\n    send \"Yes\"", |v, _| v.item().is_some_and(|i| i.item.max_stack() > 1));

    t.group("Tags");
    fn origin(c: &C) -> (Option<&'static str>, Origin) {
        let kind = tags::KINDS.iter().map(|k| k.0).find(|k| c.tag(k));
        (kind, if c.tag("own") { Origin::Script } else if c.tag("game") { Origin::Game } else { Origin::Any })
    }
    t.expression(
        &["[(game:(minecraft|vanilla|datapack|paper)|own:(custom|skript))] [(item:item|block:block|entity:entity [type])] tag[s] %texts%"],
        TAG,
        Many::As(0),
        "A group of items, blocks or mobs that the game or a script knows, such as `\"logs\"`, `\"swords\"` or `\"skeletons\"`.",
        "if player's tool is tagged with item tag \"swords\":\n    send \"Careful with that\"",
        |c| {
            let (kind, from) = origin(c);
            c.texts(0).iter().filter_map(|t| tags::find(t, kind, from)).collect::<Vec<_>>()
        },
    );
    t.expression(
        &["[(all [[of] the]|the)] [(game:(minecraft|vanilla|datapack|paper)|own:(custom|skript))] [(item:item|block:block|entity:entity [type])] tags of %item/entity/entitytype%", "%item/entity/entitytype%'[s] [(game:(minecraft|vanilla|datapack|paper)|own:(custom|skript))] [(item:item|block:block|entity:entity [type])] tags"],
        TAG,
        Many::Many,
        "All groups something is in.",
        "send \"%tags of player's tool%\"",
        |c| {
            let (kind, from) = origin(c);
            let Some(v) = c.one(0) else { return vec![] };
            tags::all(kind, from).into_iter().filter(|t| matches!(t, Value::Word(_, w) if tags::has(w, &v))).collect()
        },
    );
    t.expression(
        &["[(all [[of] the]|the)] [(game:(minecraft|vanilla|datapack|paper)|own:(custom|skript))] (item:item|block:block|entity:entity [type]) tags", "(all [[of] the]|the) [(game:(minecraft|vanilla|datapack|paper)|own:(custom|skript))] tags"],
        TAG,
        Many::Many,
        "All groups there are.",
        "loop all block tags:\n    send \"%loop-value%\"",
        |c| {
            let (kind, from) = origin(c);
            tags::all(kind, from)
        },
    );
    t.expression(&["[the] tag (contents|values) of %minecrafttag%", "%minecrafttag%'[s] tag (contents|values)"], ITEM | KIND, Many::Many, "What is in a group.", "give player random element out of tag contents of tag \"swords\"", |c| match c.one(0) {
        Some(Value::Word(_, w)) => tags::values(&w),
        _ => vec![],
    });
    t.expression(&["[the] [namespace[d]] key[s] of %minecrafttags%", "%minecrafttags%'[s] [namespace[d]] key[s]"], TEXT, Many::As(0), "The full name of a tag, such as `minecraft:logs`.", "send key of tag \"logs\"", |c| c.vals(0).iter().map(|v| v.show()).collect::<Vec<_>>());
    t.check(&["%items/entities/entitytypes% {is} tagged (as|with) %minecrafttags/texts%"], "Is it in the group?", "on right click:\n    if block is tagged with \"logs\":\n        send \"Wood\"", |v, c| {
        let (list, or) = (c.vals(1), c.is_or(1));
        let mut fits = |t: &Value| match t {
            Value::Word(_, w) => tags::has(w, v),
            t => tags::KINDS.iter().filter_map(|k| tags::find(&t.show(), Some(k.0), Origin::Any)).any(|t| matches!(&t, Value::Word(_, w) if tags::has(w, v))),
        };
        !list.is_empty() && if or { list.iter().any(&mut fits) } else { list.iter().all(&mut fits) }
    });
    t.effect(
        &["register [a[n]] [custom] (item:item|block:block|entity:entity [type]) tag named %text% (containing|using) %entitytypes/items%"],
        "Makes a group of your own. Its full name begins with `skript:`; it is gone when the server stops.",
        "on load:\n    register an item tag named \"money\" containing gold ingot and emerald",
        |c| {
            let kind = tags::KINDS.iter().map(|k| k.0).find(|k| c.tag(k))?;
            let name = c.text(0)?;
            let what: Vec<Value> = c.meanings(1).into_iter().filter_map(|m| m.into_iter().find(|v| matches!(v, Value::Kind(_)) == (kind == "entity"))).collect();
            if !tags::register(kind, &name, &what) {
                crate::server::unknown("name of a tag (use letters, digits and /._-)", &name);
            }
            Some(())
        },
    );

    t.group("Inventories and menus");
    t.property("ender[ ]chest[s] [inventory]", "players", INV, "What is in the ender chest of a player.", "add 5 diamonds to player's ender chest", |v, _| if let Value::Player(p) = v { Some(Value::Inv(Inv::World(p.ender_chest()))) } else { None });
    t.expression(
        &["[a] [new] chest inventory (named|with name) %text% [with %-number% row[s]]", "[a] [new] chest inventory with %number% row[s] [(named|with name) %-text%]", "[a] [new] chest inventory", "[a] [virtual] chest [inventory] (with size %-number%|with %-number% rows) (named|with name) %text%"],
        INV,
        Many::One,
        "A new menu with 1 to 6 rows of 9 slots. Players can't take its items; use `on inventory click`.",
        "set {_menu} to chest inventory named \"&8Shop\" with 3 rows\nset slot 13 of {_menu} to diamond named \"&bBuy\"\nopen {_menu} to player",
        |c| {
            let (name, rows) = match c.pattern() {
                0 => (c.text(0), c.int(1)),
                1 => (c.text(1), c.int(0)),
                3 => (c.text(2), c.int(0).or(c.int(1))),
                _ => (None, None),
            };
            Value::Inv(Inv::Menu(menus::new(name.unwrap_or_else(|| "Chest".into()), rows.unwrap_or(3).clamp(1, 6) as usize)))
        },
    );
    t.effect(&["(create|make) [a] [new] menu [(named|with name)] %text% with %number% row[s] [(for|to) %-players%]"], "Makes a menu; the lines below fill it, there `event-inventory` is the menu. It opens at the end if players are named.", "create a menu named \"&8Warps\" with 1 row:\n    set slot 0 of event-inventory to compass named \"&aSpawn\"\n    open event-inventory to player", |c| {
        let m = menus::new(c.text(0)?, c.int(1).unwrap_or(3).clamp(1, 6) as usize);
        c.players(2).into_iter().for_each(|p| menus::open(&m, p));
        Some(())
    })
    .with_body("menu");
    t.expression(&["[the] last (created|made) menu"], INV, Many::One, "The newest menu.", "open last created menu to player", |_| last("menu"));
    t.effect(&["(open|show) %inventory% (to|for) %players%", "(open|show) %players% %inventory%"], "Opens a menu or a chest for players, from any distance. An ender chest opens only for its owner.", "open {_menu} to player", |c| {
        let (i, p) = if c.pattern() == 0 { (0, 1) } else { (1, 0) };
        let to = c.players(p);
        match c.inventory(i)? {
            Inv::Menu(m) => to.into_iter().for_each(|p| menus::open(&m, p)),
            Inv::World(chest) => to.iter().for_each(|p| p.open_container(chest)),
            Inv::Player(_) => crate::server::unknown("inventory that can be opened", "a player's inventory"),
        }
        Some(())
    });
    t.effect(&["close [the] inventory [view] (to|of|for) %players%", "close %players%'[s] inventory [view]", "close [the] inventory [view]"], "Closes what a player looks at.", "close player's inventory", |c| {
        let who = if c.pattern() == 2 { c.ev_player().into_iter().collect() } else { c.players(0) };
        who.iter().for_each(|p| p.close_menu());
    });
    t.expression(&["[the] slot[s] %numbers% of %inventory/player%", "%inventory/player%'[s] slot[s] %numbers%"], SLOT, Many::As(0), "Slots by number. Menus count from 0 at the top left; for players 0 to 8 is the hotbar, 36 to 39 the armour, 40 the off hand.", "set slot 4 of {_menu} to barrier named \"&cClose\"", |c| {
        let (n, i) = if c.pattern() == 0 { (0, 1) } else { (1, 0) };
        let Some(inv) = c.inventory(i) else { return vec![] };
        c.vals(n).iter().filter_map(Value::num).filter(|n| *n >= 0.0 && (*n as usize) < inv.size()).map(|n| Value::Slot(inv.clone(), n as usize)).collect::<Vec<_>>()
    });
    t.expression(&["[the] first empty slot of %inventory/player%", "%inventory/player%'[s] first empty slot"], SLOT, Many::One, "The first free place.", "set first empty slot of {_menu} to stone", |c| {
        let i = c.inventory(0)?;
        let n = {
            let filled = i.filled();
            (0..room(&i)).find(|n| !filled.iter().any(|f| f.0 == *n))?
        };
        Some(Value::Slot(i, n))
    });
    t.expression(&["[the] (current|open|top) inventory [of %players%]", "%players%'[s] (current|open|top) inventory"], INV, Many::As(0), "The menu or chest a player looks at.", "if player's current inventory is {-shop}:\n    close player's inventory", |c| c.players(0).into_iter().filter_map(|p| menus::current(p).map(Inv::Menu).or_else(|| p.opened_container().map(Inv::World)).map(Value::Inv)).collect::<Vec<_>>());
    t.expression(&["[all [[of] the]] %*items% ([with]in|contained in) [[the] inventor(y|ies)] %inventories%"], SLOT, Many::Many, "The slots that have some kind of item.", "loop all diamonds in player's inventory:\n    set loop-slot to dirt", |c| {
        let what = c.items(0);
        let inv: Vec<Inv> = c.vals(1).iter().filter_map(|v| if let Value::Inv(i) = v { Some(i.clone()) } else { None }).collect();
        inv.iter().flat_map(|i| i.filled().into_iter().filter(|(_, x)| what.iter().any(|w| w.matches(x))).map(|(n, _)| Value::Slot(i.clone(), n)).collect::<Vec<_>>()).collect::<Vec<_>>()
    });
    t.expression(&["[all [[of] the]] items ([with]in|of|contained in) [[the] inventor(y|ies)] %inventories%"], SLOT, Many::Many, "Every filled slot.", "loop items in player's inventory:\n    send \"%loop-value%\"", |c| {
        c.vals(0).iter().filter_map(|v| if let Value::Inv(i) = v { Some(i.clone()) } else { None }).flat_map(|i| i.filled().into_iter().map(|(n, _)| Value::Slot(i.clone(), n)).collect::<Vec<_>>()).collect::<Vec<_>>()
    });
    t.expression(&["[the] (amount|number|count) of %items% (in|of) %inventory/player%"], NUM, Many::One, "How many of an item someone has.", "if amount of diamonds in player's inventory >= 10:\n    send \"Rich\"", |c| {
        let i = c.inventory(1)?;
        Some(c.items(0).iter().map(|w| super::language::count(&i, w)).sum::<i32>())
    });
    t.expression(&["[the] number of rows of %inventory%", "[the] (amount of rows|rows|row count) of %inventory%"], NUM, Many::One, "How many rows a menu has.", "send rows of {_menu}", |c| c.inventory(0).map(|i| i.size() / 9));
    t.expression(&["[the] viewers of %inventory%", "%inventory%'[s] viewers"], PLAYER, Many::Many, "Who looks at a menu.", "loop viewers of {-shop}:\n    send \"Sale!\" to loop-value", |c| match c.inventory(0) {
        Some(Inv::Menu(m)) => m.viewers.borrow().clone(),
        Some(Inv::World(chest)) => gourd_plugin::players().into_iter().filter(|p| p.opened_container() == Some(chest)).collect(),
        _ => vec![],
    });
    // after those above, so that "items in {_block}'s inventory" is about the block
    t.expression(&["[the] inventor(y|ies) of %players/blocks%", "%players/blocks%'[s] inventor(y|ies)"], INV, Many::As(0), "What a player carries, or what is in a chest, barrel, furnace, hopper and so on.", "on right click on chest:\n    add diamond to inventory of event-block", |c| c.vals(0).iter().filter_map(|v| v.to(INV)).collect::<Vec<_>>());
    t.condition(&["%inventory/player% (can hold|{has} [enough] (space|room) (for|to hold)) %items%", "%inventory/player% not:(can't|cannot|can not) hold %items%"], "Is there room?", "if player's inventory has space for 5 diamonds:\n    give player 5 diamonds", |c| {
        let Some(i) = c.inventory(0) else { return false };
        let (room, filled) = (room(&i), i.filled());
        let filled: Vec<_> = filled.iter().filter(|f| f.0 < room).collect();
        c.items(1).iter().all(|w| {
            let max = w.item.max_stack().max(1);
            let there: i32 = filled.iter().filter(|f| w.matches(&f.1)).map(|f| (max - f.1.amount()).max(0)).sum();
            there + (room - filled.len()) as i32 * max >= w.item.amount()
        })
    });
    t.effect(&["drop %items% [%-direction% %locations%] [without velocity]"], "Lets items lie on the ground.", "drop 3 diamonds at player", |c| {
        let items = c.items(0);
        for l in c.places(1, 2) {
            for i in &items {
                if let Some(e) = l.world.drop_item(l.pos, i.pick()) {
                    set_last("entity", Value::Entity(e));
                }
            }
        }
    });
}

/// How many slots things can be put into; armour doesn't count.
fn room(i: &Inv) -> usize {
    if matches!(i, Inv::Player(_)) { 36 } else { i.size() }
}
fn name_of(v: &Value) -> Option<Value> {
    Some(match v {
        Value::Item(_) | Value::Slot(..) => from_game(v.item()?.item.custom_name()?).into(),
        Value::Inv(Inv::Menu(m)) => Value::Text(m.title.borrow().clone()),
        v => v.show().into(),
    })
}
