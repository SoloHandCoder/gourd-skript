//! Colours and styles in text.
//!
//! Inside the plugin, text that a script wrote as colour is a `§` code. An `&` in a value stays an `&`: what players type
//! can't get colours by itself.

/// Name, code, colour.
pub const COLORS: &[(&str, char, u32)] = &[
    ("black", '0', 0x000000),
    ("dark blue", '1', 0x0000AA),
    ("dark green", '2', 0x00AA00),
    ("dark aqua", '3', 0x00AAAA),
    ("dark red", '4', 0xAA0000),
    ("dark purple", '5', 0xAA00AA),
    ("gold", '6', 0xFFAA00),
    ("gray", '7', 0xAAAAAA),
    ("dark gray", '8', 0x555555),
    ("blue", '9', 0x5555FF),
    ("green", 'a', 0x55FF55),
    ("aqua", 'b', 0x55FFFF),
    ("red", 'c', 0xFF5555),
    ("light purple", 'd', 0xFF55FF),
    ("yellow", 'e', 0xFFFF55),
    ("white", 'f', 0xFFFFFF),
];
const OTHER_NAMES: &[(&str, &str)] = &[
    ("orange", "gold"),
    ("purple", "dark purple"),
    ("magenta", "light purple"),
    ("pink", "light purple"),
    ("light red", "red"),
    ("light green", "green"),
    ("lime", "green"),
    ("lime green", "green"),
    ("light aqua", "aqua"),
    ("cyan", "dark aqua"),
    ("dark cyan", "dark aqua"),
    ("turquoise", "dark aqua"),
    ("dark turquoise", "dark aqua"),
    ("light cyan", "aqua"),
    ("light blue", "blue"),
    ("indigo", "blue"),
    ("light yellow", "yellow"),
    ("dark yellow", "gold"),
    ("light gray", "gray"),
    ("silver", "gray"),
    ("brown", "gold"),
];
const STYLES: &[(&str, char)] = &[
    ("bold", 'l'),
    ("b", 'l'),
    ("italic", 'o'),
    ("italics", 'o'),
    ("i", 'o'),
    ("underlined", 'n'),
    ("underline", 'n'),
    ("u", 'n'),
    ("strikethrough", 'm'),
    ("strike", 'm'),
    ("st", 'm'),
    ("s", 'm'),
    ("magic", 'k'),
    ("obfuscated", 'k'),
    ("obf", 'k'),
    ("o", 'k'),
    ("reset", 'r'),
    ("r", 'r'),
];

/// Finds a colour by name: `red`, `dark red`, `#ff0000`.
pub fn color(name: &str) -> Option<u32> {
    let name = name.trim().to_lowercase().replace(['_', '-'], " ").replace("grey", "gray");
    if let Some(hex) = name.strip_prefix('#') {
        return (hex.len() == 6).then(|| u32::from_str_radix(hex, 16).ok()).flatten();
    }
    let name = OTHER_NAMES.iter().find(|n| n.0 == name).map_or(&*name, |n| n.1);
    COLORS.iter().find(|c| c.0 == name).map(|c| c.2)
}
pub fn color_name(rgb: u32) -> String {
    COLORS.iter().find(|c| c.2 == rgb).map_or_else(|| format!("#{rgb:06x}"), |c| c.0.into())
}
/// What to write before text to give it this colour.
pub fn color_code(rgb: u32) -> String {
    COLORS.iter().find(|c| c.2 == rgb).map_or_else(|| format!("§#{rgb:06x}"), |c| format!("§{}", c.1))
}

const OPEN: char = '\u{E000}';
const MIDDLE: char = '\u{E001}';
const CLOSE: char = '\u{E002}';
const LITERAL: char = '\u{E003}';

/// Turns `&a`, `<red>`, `<#ff0000>`, `<link:...>` and so on into what the plugin uses inside.
pub fn format(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    let mut open = false;
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        match c {
            '&' | '§' if after.starts_with('#') && after.len() > 6 && after.as_bytes()[1..7].iter().all(u8::is_ascii_hexdigit) => {
                out.push('§');
                out.push_str(&after[..7]);
                rest = &after[7..];
                continue;
            }
            // &x&f&f&0&0&0&0
            '&' | '§' if after.starts_with(['x', 'X']) => {
                let digits: String = after[1..].chars().take(12).filter(|c| !"&§".contains(*c)).collect();
                let len: usize = after.chars().take(13).map(char::len_utf8).sum();
                if digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                    out += &format!("§#{digits}");
                    rest = &after[len..];
                    continue;
                }
                out.push(c);
            }
            '&' | '§' if after.starts_with(|c: char| "0123456789abcdefklmnorABCDEFKLMNOR".contains(c)) => {
                out.push('§');
                out.push(after.as_bytes()[0].to_ascii_lowercase() as char);
                rest = &after[1..];
                continue;
            }
            '<' => {
                if let Some((tag, r)) = after.split_once('>') {
                    if let Some(t) = tag_of(tag, &mut open) {
                        out += &t;
                        rest = r;
                        continue;
                    }
                }
                out.push(c);
            }
            _ => out.push(c),
        }
        rest = after;
    }
    if open {
        out.push(CLOSE);
    }
    out
}
fn tag_of(tag: &str, open: &mut bool) -> Option<String> {
    if let Some(rgb) = color(tag) {
        return Some(color_code(rgb));
    }
    let low = tag.to_lowercase();
    if let Some(s) = STYLES.iter().find(|s| s.0 == low) {
        return Some(format!("§{}", s.1));
    }
    if low == "newline" || low == "nl" || low == "br" {
        return Some("\n".into());
    }
    if let Some(end) = low.strip_prefix('/') {
        // ends a clickable part, or a colour
        if ["link", "url", "open_url", "cmd", "command", "run_command", "sgt", "suggest_command", "tooltip", "hover", "ins", "copy", "clipboard"].contains(&end) {
            return Some(if std::mem::take(open) { CLOSE.to_string() } else { String::new() });
        }
        return (color(end).is_some() || STYLES.iter().any(|s| s.0 == end)).then(|| "§r".to_owned());
    }
    let (name, value) = tag.split_once(':')?;
    if name.eq_ignore_ascii_case("color") || name.eq_ignore_ascii_case("colour") {
        return Some(color_code(color(value)?));
    }
    let value = value.trim_matches(['"', '\'']);
    let key = match &*name.to_lowercase() {
        "link" | "url" | "open_url" => "url",
        "cmd" | "command" | "run_command" => "command",
        "sgt" | "suggest_command" | "suggest" => "suggest",
        "tooltip" | "hover" | "show_text" | "ttp" => "hover",
        "copy" | "clipboard" | "copy_to_clipboard" => "copy",
        _ => return None,
    };
    let mut text = String::new();
    if *open {
        text.push(CLOSE);
    }
    *open = true;
    let value = if key == "hover" { format(value) } else { value.to_owned() };
    text += &format!("{OPEN}{{\"{key}\":{}}}{MIDDLE}", serde_json::to_string(&value).unwrap_or_default());
    Some(text)
}

/// Makes text ready for the game: only `§` colours work.
pub fn out(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for c in s.chars() {
        if c == '&' {
            out.push(LITERAL);
        }
        out.push(c);
    }
    out
}
/// Text from the game (item names, for example) as the plugin keeps it.
pub fn from_game(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            LITERAL => out.extend(chars.next()),
            '&' if chars.peek().is_some_and(|c| "#0123456789abcdefklmnor".contains(*c)) => out.push('§'),
            c => out.push(c),
        }
    }
    out
}
/// Text a player wrote, without the special characters of clickable text.
pub fn clean(s: &str) -> String {
    s.chars().filter(|c| !('\u{E000}'..='\u{E003}').contains(c) && *c != '§').collect()
}
/// Without colours and styles.
pub fn uncolored(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '§' => {
                if chars.next() == Some('#') {
                    chars.by_ref().take(6).for_each(drop);
                }
            }
            OPEN => while chars.next().is_some_and(|c| c != MIDDLE) {},
            CLOSE | LITERAL => {}
            c => out.push(c),
        }
    }
    out
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colours() {
        assert_eq!(format("&aHi <red>you <#FF0000>x <bold>b & c < d"), "§aHi §cyou §#ff0000x §lb & c < d");
        assert_eq!(format("&x&f&f&0&0&0&0Hi &z"), "§#ff0000Hi &z");
        assert_eq!(format("<dark red>a</dark red>"), "§4a§r");
        assert_eq!(uncolored(&format("&a<#123456>Hi <link:https://x.y>there")), "Hi there");
        assert_eq!(out("a & §b"), "a \u{E003}& §b");
        assert_eq!(from_game("&aHi \u{E003}&a"), "§aHi &a");
    }
    #[test]
    fn clickable() {
        let t = format("<cmd:/spawn>Go<tooltip:&aX>here");
        assert_eq!(t, "\u{E000}{\"command\":\"/spawn\"}\u{E001}Go\u{E002}\u{E000}{\"hover\":\"§aX\"}\u{E001}here\u{E002}");
        assert_eq!(uncolored(&t), "Gohere");
    }
}
