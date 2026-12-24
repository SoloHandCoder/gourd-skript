//! Finds items, mobs, effects and so on by the names people write for them.
use gourd_plugin::NameKind;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(Default)]
struct Names {
    lists: HashMap<NameKind, Vec<Rc<str>>>,
    sets: HashMap<NameKind, HashSet<Rc<str>>>,
}
thread_local! {
    static NAMES: RefCell<Names> = RefCell::default();
    static ITEMS: RefCell<HashMap<String, Option<Rc<[Rc<str>]>>>> = RefCell::default();
}
const KINDS: [NameKind; 9] = [
    NameKind::Item,
    NameKind::Block,
    NameKind::Entity,
    NameKind::Sound,
    NameKind::Particle,
    NameKind::Effect,
    NameKind::Enchantment,
    NameKind::Biome,
    NameKind::DamageType,
];

/// Asks for all names once.
pub fn load(source: impl Fn(NameKind) -> Vec<String>) {
    NAMES.with_borrow_mut(|n| {
        for k in KINDS {
            let list: Vec<Rc<str>> = source(k).into_iter().map(|s| s.trim_start_matches("minecraft:").into()).collect();
            n.sets.insert(k, list.iter().cloned().collect());
            n.lists.insert(k, list);
        }
    });
}
pub fn all(kind: NameKind) -> Vec<Rc<str>> {
    NAMES.with_borrow(|n| n.lists.get(&kind).cloned().unwrap_or_default())
}
pub fn exists(kind: NameKind, name: &str) -> bool {
    NAMES.with_borrow(|n| n.sets.get(&kind).is_some_and(|s| s.contains(name)))
}
fn exact(kind: NameKind, name: &str) -> Option<Rc<str>> {
    NAMES.with_borrow(|n| n.sets.get(&kind)?.get(name).cloned())
}
/// `Diamond Swords` becomes `diamond_swords`.
fn id_style(s: &str) -> String {
    s.trim().to_lowercase().trim_start_matches("minecraft:").replace([' ', '-', '\''], "_")
}
/// The word itself and what it could be the plural of.
fn singulars(s: &str) -> Vec<String> {
    let mut out = vec![s.to_owned()];
    if let Some(x) = s.strip_suffix("ies") {
        out.push(format!("{x}y"));
    }
    for (many, one) in [("ves", "f"), ("ves", "fe"), ("men", "man"), ("es", ""), ("s", "")] {
        if let Some(x) = s.strip_suffix(many) {
            out.push(format!("{x}{one}"));
        }
    }
    out
}

/// Names from older versions of the game and everyday names.
const ITEM_NAMES: &[(&str, &str)] = &[
    ("workbench", "crafting_table"),
    ("crafting_bench", "crafting_table"),
    ("grass", "grass_block"),
    ("tall_grass", "short_grass"),
    ("steak", "cooked_beef"),
    ("cooked_steak", "cooked_beef"),
    ("raw_beef", "beef"),
    ("raw_chicken", "chicken"),
    ("raw_porkchop", "porkchop"),
    ("raw_pork", "porkchop"),
    ("cooked_pork", "cooked_porkchop"),
    ("raw_mutton", "mutton"),
    ("raw_fish", "cod"),
    ("cooked_fish", "cooked_cod"),
    ("lapis", "lapis_lazuli"),
    ("lapis_ore", "lapis_ore"),
    ("nether_warts", "nether_wart"),
    ("ender_eye", "ender_eye"),
    ("eye_of_ender", "ender_eye"),
    ("enchantment_table", "enchanting_table"),
    ("enchanted_apple", "enchanted_golden_apple"),
    ("god_apple", "enchanted_golden_apple"),
    ("book_and_quill", "writable_book"),
    ("mob_spawner", "spawner"),
    ("monster_spawner", "spawner"),
    ("exp_bottle", "experience_bottle"),
    ("xp_bottle", "experience_bottle"),
    ("bottle_o_enchanting", "experience_bottle"),
    ("fireball", "fire_charge"),
    ("firework", "firework_rocket"),
    ("sulphur", "gunpowder"),
    ("redstone_dust", "redstone"),
    ("leash", "lead"),
    ("empty_map", "map"),
    ("water_bottle", "potion"),
    ("melon_block", "melon"),
    ("melon_slice", "melon_slice"),
    ("brick_block", "bricks"),
    ("nether_brick_block", "nether_bricks"),
    ("nether_quartz", "quartz"),
    ("player_skull", "player_head"),
    ("skull", "player_head"),
    ("head", "player_head"),
    ("skeleton_head", "skeleton_skull"),
    ("wither_skeleton_head", "wither_skeleton_skull"),
    ("bed", "red_bed"),
    ("glass", "glass"),
    ("glass_pane", "glass_pane"),
    ("ice", "ice"),
    ("iron_bar", "iron_bars"),
    ("chain", "iron_chain"),
    ("slimeball", "slime_ball"),
    ("snow_layer", "snow"),
    ("still_water", "water"),
    ("stationary_water", "water"),
    ("still_lava", "lava"),
    ("stationary_lava", "lava"),
    ("piston_base", "piston"),
    ("noteblock", "note_block"),
    ("command", "command_block"),
    ("ink_sac", "ink_sac"),
    ("wood_sword", "wooden_sword"),
    ("cactus_green", "green_dye"),
    ("rose_red", "red_dye"),
    ("rose", "poppy"),
    ("burning_furnace", "furnace"),
    ("repeater", "repeater"),
    ("redstone_repeater", "repeater"),
    ("redstone_comparator", "comparator"),
    ("totem", "totem_of_undying"),
    ("nothing", "air"),
    ("empty_hand", "air"),
];

/// Ids of the items or blocks with this name. More than one for groups such as `sword`.
pub fn items(name: &str) -> Option<Rc<[Rc<str>]>> {
    let id = id_style(name);
    if let Some(r) = ITEMS.with_borrow(|c| c.get(&id).cloned()) {
        return r;
    }
    let r = find_items(&id);
    ITEMS.with_borrow_mut(|c| {
        // aliases must stay
        if c.len() < 5000 {
            c.insert(id, r.clone());
        }
    });
    r
}
/// Another name for items, from the `aliases:` section of a script.
pub fn add_alias(name: &str, list: &str) -> bool {
    let mut all = vec![];
    for i in list.split(',') {
        let i = i.trim();
        let i = i.strip_prefix("any ").or(i.strip_prefix("a ")).unwrap_or(i);
        match items(i) {
            Some(i) => all.extend(i.iter().cloned()),
            None => return false,
        }
    }
    ITEMS.with_borrow_mut(|c| c.insert(id_style(name), Some(all.into())));
    true
}
fn find_items(id: &str) -> Option<Rc<[Rc<str>]>> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return None;
    }
    let one = |id: &str| exact(NameKind::Item, id).or_else(|| exact(NameKind::Block, id));
    if id == "air" {
        return Some(Rc::new(["air".into()]));
    }
    let short = id.strip_suffix("_block").or_else(|| id.strip_suffix("_item"));
    for name in singulars(id).iter().map(String::as_str).chain(short) {
        let other = ITEM_NAMES.iter().find(|n| n.0 == name).map(|n| n.1);
        let gold = name.strip_prefix("gold_").map(|r| format!("golden_{r}"));
        let wood = name.strip_prefix("wood_").map(|r| format!("wooden_{r}"));
        for n in [other, Some(name), gold.as_deref(), wood.as_deref()].into_iter().flatten() {
            if let Some(i) = one(n) {
                return Some(Rc::new([i]));
            }
        }
    }
    for name in singulars(id) {
        let end = format!("_{name}");
        let group = |k| all(k).into_iter().filter(|n| n.ends_with(&end)).collect::<Vec<_>>();
        let mut found = group(NameKind::Item);
        for b in group(NameKind::Block) {
            if !found.contains(&b) {
                found.push(b);
            }
        }
        if !found.is_empty() {
            return Some(found.into());
        }
    }
    None
}

/// An effect, enchantment, biome, sound or particle.
pub fn find(kind: NameKind, name: &str) -> Option<Rc<str>> {
    let id = id_style(name);
    let id = match (kind, id.as_str()) {
        (NameKind::Effect, "swiftness" | "fast") => "speed",
        (NameKind::Effect, "slow") => "slowness",
        (NameKind::Effect, "jump" | "leaping" | "jump_boost") => "jump_boost",
        (NameKind::Effect, "healing" | "instant_heal" | "heal") => "instant_health",
        (NameKind::Effect, "harming" | "harm") => "instant_damage",
        (NameKind::Effect, "confusion") => "nausea",
        (NameKind::Effect, "damage_resistance") => "resistance",
        (NameKind::Effect, "increase_damage") => "strength",
        (NameKind::Effect, "fast_digging") => "haste",
        (NameKind::Effect, "slow_digging") => "mining_fatigue",
        (NameKind::Effect, "bad_luck") => "unluck",
        (NameKind::Enchantment, "sweeping") => "sweeping_edge",
        (NameKind::Enchantment, "vanishing") => "vanishing_curse",
        (NameKind::Enchantment, "curse_of_vanishing") => "vanishing_curse",
        (NameKind::Enchantment, "curse_of_binding") => "binding_curse",
        (NameKind::Particle, "redstone" | "redstone_dust" | "coloured_dust") => "dust",
        (NameKind::Particle, "fire") => "flame",
        (NameKind::Particle, "mobspawner_flames") => "flame",
        (NameKind::Particle, "hearts" | "love_hearts") => "heart",
        (NameKind::Particle, "large_explosion") => "explosion",
        (NameKind::Particle, "ender_signal" | "purple") => "portal",
        _ => &id,
    }
    .to_owned();
    singulars(&id).iter().find_map(|n| exact(kind, n))
}
/// `ENTITY_PLAYER_LEVELUP`, as Bukkit writes sounds, and `entity.player.levelup` are the same.
pub fn sound(name: &str) -> Option<Rc<str>> {
    let name = name.trim().to_lowercase();
    let name = name.trim_start_matches("minecraft:");
    exact(NameKind::Sound, name).or_else(|| {
        let flat = |s: &str| s.replace(['.', ' '], "_");
        let wanted = flat(name);
        all(NameKind::Sound).into_iter().find(|s| flat(s) == wanted)
    })
}

/// Groups of mobs.
const GROUPS: &[(&str, &[&str])] = &[
    ("entity", &["*"]),
    ("living_entity", &["*living"]),
    ("creature", &["*living"]),
    ("mob", &["*mob"]),
    ("monster", &["*monster"]),
    ("hostile", &["*monster"]),
    ("animal", &["*animal"]),
    ("projectile", &["arrow", "spectral_arrow", "snowball", "egg", "ender_pearl", "trident", "fireball", "small_fireball", "wither_skull", "dragon_fireball"]),
    ("human", &["player"]),
    ("boat", &["*boat"]),
    ("chest_boat", &["*chest boat"]),
    ("minecart", &["minecart", "chest_minecart", "furnace_minecart", "hopper_minecart", "tnt_minecart"]),
];
const MONSTERS: &[&str] = &[
    "zombie", "husk", "drowned", "zombie_villager", "zombified_piglin", "skeleton", "stray", "bogged", "wither_skeleton", "creeper", "spider",
    "cave_spider", "enderman", "endermite", "silverfish", "witch", "blaze", "ghast", "magma_cube", "slime", "phantom", "guardian", "elder_guardian",
    "shulker", "vex", "vindicator", "evoker", "pillager", "ravager", "illusioner", "hoglin", "zoglin", "piglin_brute", "piglin", "warden", "wither",
    "ender_dragon", "breeze", "creaking", "giant", "parched",
];
const OTHER_MOBS: &[&str] = &["villager", "wandering_trader", "iron_golem", "snow_golem", "copper_golem", "bat"];
const ANIMALS: &[&str] = &[
    "pig", "cow", "sheep", "chicken", "rabbit", "horse", "donkey", "mule", "skeleton_horse", "zombie_horse", "llama", "trader_llama", "wolf", "cat",
    "ocelot", "parrot", "fox", "panda", "polar_bear", "bee", "turtle", "goat", "mooshroom", "frog", "tadpole", "axolotl", "camel", "sniffer",
    "armadillo", "strider", "squid", "glow_squid", "cod", "salmon", "pufferfish", "tropical_fish", "dolphin", "allay", "happy_ghast", "nautilus",
    "camel_husk", "zombie_nautilus",
];

/// The id of a type of entity, or of a group of them.
pub fn entity(name: &str) -> Option<Rc<str>> {
    let id = id_style(name);
    for n in singulars(&id) {
        if GROUPS.iter().any(|g| g.0 == n) {
            return Some(n.into());
        }
        let n = match n.as_str() {
            "dropped_item" | "item_entity" => "item",
            "primed_tnt" => "tnt",
            "lightning" => "lightning_bolt",
            "zombie_pigman" | "pigman" => "zombified_piglin",
            "snowman" => "snow_golem",
            "golem" => "iron_golem",
            "dragon" => "ender_dragon",
            "wither_boss" => "wither",
            "firework" => "firework_rocket",
            "xp_orb" | "exp_orb" | "xp" => "experience_orb",
            "falling_sand" => "falling_block",
            "leash_hitch" => "leash_knot",
            n => n,
        };
        if let Some(e) = exact(NameKind::Entity, n) {
            return Some(e);
        }
    }
    None
}
/// Is something of the type `id` a `kind`, which can be a group?
pub fn entity_is(id: &str, kind: &str) -> bool {
    if id == kind {
        return true;
    }
    let Some((_, members)) = GROUPS.iter().find(|g| g.0 == kind) else { return false };
    let (monster, animal) = (MONSTERS.contains(&id), ANIMALS.contains(&id));
    let mob = monster || animal || OTHER_MOBS.contains(&id);
    members.iter().any(|m| match *m {
        "*" => true,
        "*living" => mob || id == "player" || id == "armor_stand",
        "*mob" => mob,
        "*monster" => monster,
        "*animal" => animal,
        "*boat" => id.ends_with("_boat") || id.ends_with("_raft"),
        "*chest boat" => id.ends_with("_chest_boat") || id.ends_with("_chest_raft"),
        m => m == id,
    })
}
pub fn is_group(kind: &str) -> bool {
    GROUPS.iter().any(|g| g.0 == kind) && !["minecart", "boat", "chest_boat"].contains(&kind)
}

/// The known name closest to a mistyped one.
pub fn closest(kind: NameKind, name: &str) -> Option<Rc<str>> {
    let id = id_style(name);
    let list = all(kind);
    list.iter().map(|n| (distance(n, &id), n)).filter(|d| d.0 <= 1 + id.len() / 4).min_by_key(|d| d.0).map(|d| d.1.clone())
}
/// How many letters must be changed, added, removed or swapped.
pub fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 12 {
        return 99;
    }
    let mut before: Vec<usize> = vec![];
    let mut last: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let mut d = (last[j] + 1).min(row[j - 1] + 1).min(last[j - 1] + usize::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(before[j - 2] + 1);
            }
            row.push(d);
        }
        before = std::mem::replace(&mut last, row);
    }
    last[b.len()]
}

pub fn registry_of(k: NameKind) -> &'static str {
    match k {
            NameKind::Item => "item",
            NameKind::Block => "block",
            NameKind::Entity => "entity_type",
            NameKind::Sound => "sound_event",
            NameKind::Particle => "particle_type",
            NameKind::Effect => "mob_effect",
            NameKind::Enchantment => "enchantment",
            NameKind::Biome => "worldgen/biome",
            NameKind::DamageType => "damage_type",
        }
}
/// The names for tests, which have no server to ask.
#[cfg(test)]
pub fn load_for_tests() {
    load(|k| {
        gourd_data::registry(registry_of(k)).iter().map(|s| s.to_string()).collect()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(n: &str) -> String {
        load_for_tests();
        items(n).map_or("-".into(), |l| if l.len() == 1 { l[0].to_string() } else { format!("{} kinds", l.len()) })
    }
    #[test]
    fn item_names() {
        assert_eq!(item("diamond sword"), "diamond_sword");
        assert_eq!(item("Diamond Swords"), "diamond_sword");
        assert_eq!(item("minecraft:stone"), "stone");
        assert_eq!(item("gold helmet"), "golden_helmet");
        assert_eq!(item("steak"), "cooked_beef");
        assert_eq!(item("water"), "water");
        assert_eq!(item("torches"), "torch");
        assert_eq!(item("glass"), "glass");
        assert!(item("sword").ends_with("kinds") && item("logs").ends_with("kinds"));
        assert_eq!(item("blah"), "-");
        for n in ITEM_NAMES {
            assert_ne!(item(n.1), "-", "{n:?}");
        }
    }
    #[test]
    fn other_names() {
        load_for_tests();
        assert_eq!(&*entity("zombies").unwrap(), "zombie");
        assert_eq!(&*entity("wolves").unwrap(), "wolf");
        assert!(entity_is("zombie", "monster") && !entity_is("cow", "monster") && entity_is("cow", "entity"));
        assert_eq!(&*sound("ENTITY_PLAYER_LEVELUP").unwrap(), "entity.player.levelup");
        assert_eq!(&*closest(NameKind::Item, "dimond sword").unwrap(), "diamond_sword");
        assert_eq!(distance("ab", "ba"), 1);
        for m in MONSTERS.iter().chain(ANIMALS).chain(OTHER_MOBS) {
            assert!(entity(m).is_some(), "{m}");
        }
    }
}
