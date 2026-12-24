//! The types values can have. A [`Ty`] can stand for several types at once.
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Ty(pub u64);

macro_rules! types {
    ($($name:ident $bit:literal $singular:literal $plural:literal $($also:literal)*;)*) => {
        $(pub const $name: Ty = Ty(1 << $bit);)*
        /// Type, name, plural name, other names that mean the same.
        pub const ALL: &[(Ty, &str, &str, &[&str])] = &[$(($name, $singular, $plural, &[$($also),*])),*];
    };
}
types! {
    NUM 0 "number" "numbers" "integer" "integers" "int" "ints" "long" "longs" "num" "float" "double";
    BOOL 1 "boolean" "booleans" "bool";
    TEXT 2 "text" "texts" "string" "strings" "textcomponent" "textcomponents";
    PLAYER 3 "player" "players" "offline player" "offline players" "offlineplayer" "offlineplayers";
    ENTITY 4 "entity" "entities" "living entity" "living entities" "livingentity" "livingentities" "projectile" "projectiles";
    BLOCK 5 "block" "blocks";
    LOC 6 "location" "locations" "position" "positions";
    WORLD 7 "world" "worlds";
    ITEM 8 "item" "items" "itemstack" "itemstacks" "item stack" "itemtype" "itemtypes" "item type" "item types" "material" "materials";
    VECTOR 9 "vector" "vectors";
    SPAN 10 "timespan" "timespans" "time span";
    DATE 11 "date" "dates";
    TIME 12 "time" "times";
    MODE 13 "gamemode" "gamemodes" "game mode";
    COLOR 14 "color" "colors" "colour" "colours";
    KIND 15 "entitytype" "entitytypes" "entity type" "entity types" "entitydata" "entitydatas";
    ENCH 16 "enchantment" "enchantments" "enchantmenttype" "enchantmenttypes" "enchantment type" "enchantment types";
    EFFECT 17 "potion effect type" "potion effect types" "potioneffecttype" "potioneffecttypes" "potion effect" "potion effects";
    INV 18 "inventory" "inventories";
    SLOT 19 "slot" "slots";
    BAR 20 "bossbar" "bossbars" "boss bar" "boss bars";
    CONSOLE 21 "console" "consoles";
    DIR 22 "direction" "directions";
    CAUSE 23 "damage cause" "damage causes" "damagecause" "damagecauses";
    WEATHER 24 "weather type" "weather types" "weathertype" "weathertypes";
    BIOME 25 "biome" "biomes";
    CLICK 26 "click type" "click types" "clicktype" "clicktypes";
    SOUND 27 "sound" "sounds";
    PARTICLE 28 "particle" "particles";
    SCRIPT 29 "script" "scripts";
    TAG 30 "minecraft tag" "minecraft tags" "minecrafttag" "minecrafttags" "tag" "tags";
    QUEUE 31 "queue" "queues";
    ENVIRONMENT 33 "environment" "environments" "world environment" "world environments";
    FUNC 32 "function" "functions" "executable" "executables";
}
pub const ANY: Ty = Ty((1 << 40) - 1);
/// Who runs a command.
pub const SENDER: Ty = Ty(PLAYER.0 | CONSOLE.0);

impl std::ops::BitOr for Ty {
    type Output = Ty;
    fn bitor(self, o: Ty) -> Ty {
        Ty(self.0 | o.0)
    }
}
impl std::ops::BitAnd for Ty {
    type Output = Ty;
    fn bitand(self, o: Ty) -> Ty {
        Ty(self.0 & o.0)
    }
}
impl Ty {
    pub fn has(self, o: Ty) -> bool {
        self.0 & o.0 != 0
    }
    /// Can a value of this type be used where `want` is needed?
    pub fn fits(self, want: Ty) -> bool {
        if self.has(want) {
            return true;
        }
        let from = |a: Ty, b: Ty| self.has(a) && want.has(b);
        from(PLAYER | BLOCK | ENTITY | SLOT, LOC)
            || from(PLAYER, ENTITY)
            || from(ENTITY, PLAYER)
            || from(BLOCK | SLOT, ITEM)
            || from(PLAYER | BLOCK, INV)
            || from(LOC, BLOCK)
    }
}
impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if *self == ANY {
            return f.write_str("object");
        }
        let names: Vec<_> = ALL.iter().filter(|t| t.0.has(*self)).map(|t| t.1).collect();
        f.write_str(&names.join(" or "))
    }
}
/// `players` gives (PLAYER, true). Several names can be joined with `/`.
pub fn by_names(names: &str) -> Option<(Ty, bool)> {
    let mut out = (Ty(0), false);
    for n in names.split('/') {
        let (t, plural) = by_name(n)?;
        out = (out.0 | t, out.1 || plural);
    }
    Some(out)
}
pub fn by_name(name: &str) -> Option<(Ty, bool)> {
    match name {
        "object" | "any" => return Some((ANY, false)),
        "objects" => return Some((ANY, true)),
        "sender" | "commandsender" | "command sender" => return Some((SENDER, false)),
        "senders" | "commandsenders" => return Some((SENDER, true)),
        _ => {}
    }
    ALL.iter().find_map(|t| match name {
        _ if name == t.1 => Some((t.0, false)),
        _ if name == t.2 => Some((t.0, true)),
        _ => t.3.contains(&name).then(|| (t.0, name.ends_with('s'))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        assert_eq!(by_name("players"), Some((PLAYER, true)));
        assert_eq!(by_names("player/console"), Some((SENDER, false)));
        assert_eq!(by_name("thing"), None);
        assert_eq!(SENDER.to_string(), "player or console");
        assert!(PLAYER.fits(LOC) && !LOC.fits(PLAYER) && PLAYER.fits(ANY));
    }
}
