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
/// Before the colours of a gradient, `ff0000:00ff00`; then comes `MIDDLE`.
const GRADIENT: char = '\u{E004}';
const GRADIENT_END: char = '\u{E005}';
/// More steps can't be told apart, and long texts would get much longer.
const STEPS: usize = 100;

/// Turns `&a`, `<red>`, `<#ff0000>`, `<link:...>` and so on into what the plugin uses inside.
pub fn format(s: &str) -> String {
    gradients(marked(s))
}
/// Like [`format`], but gradients are only marked: they need the whole text, with everything that is put in.
pub fn marked(s: &str) -> String {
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
                let code = after.as_bytes()[0].to_ascii_lowercase() as char;
                // a reset also stops a gradient
                if code == 'r' {
                    out.push(GRADIENT_END);
                }
                out.push('§');
                out.push(code);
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
/// Text in a gradient, from the first colour to the last.
pub fn gradient(s: &str, colors: &[u32]) -> String {
    gradients(format!("{}{s}{GRADIENT_END}", start_of(colors)))
}
pub fn rainbow(s: &str) -> String {
    gradient(s, &RAINBOW)
}
const RAINBOW: [u32; 7] = [0xFF5555, 0xFFAA33, 0xFFFF55, 0x55FF55, 0x55FFFF, 0x7777FF, 0xFF55FF];
fn start_of(colors: &[u32]) -> String {
    let all: Vec<String> = colors.iter().map(|c| format!("{c:06x}")).collect();
    format!("{GRADIENT}{}{MIDDLE}", all.join(":"))
}
/// A colour at a place between 0 and 1.
pub fn mix(colors: &[u32], at: f64) -> u32 {
    let at = at * (colors.len() - 1) as f64;
    let i = (at as usize).min(colors.len().saturating_sub(2));
    let (a, b) = (colors[i], *colors.get(i + 1).unwrap_or(&colors[i]));
    [16, 8, 0].iter().fold(0, |sum, shift| {
        let (a, b) = (f64::from(a >> shift & 255), f64::from(b >> shift & 255));
        sum | ((a + (b - a) * (at - i as f64)).round() as u32) << shift
    })
}
/// Something in text: a code like `§a`, the start of a clickable part, or a letter.
pub fn piece(s: &str) -> (&str, bool) {
    let mut chars = s.chars();
    let first = chars.next().unwrap_or_default();
    let len = match first {
        '§' if s[2..].starts_with('#') => s.char_indices().nth(8).map_or(s.len(), |i| i.0),
        '§' => 2 + chars.next().map_or(0, char::len_utf8),
        OPEN | GRADIENT => s.find(MIDDLE).map_or(s.len(), |i| i + MIDDLE.len_utf8()),
        c => c.len_utf8(),
    };
    (&s[..len], !matches!(first, '§' | OPEN | GRADIENT | GRADIENT_END | CLOSE | LITERAL))
}
/// Gives the letters of all gradients their colours. Styles go on, and a colour inside counts until its closing tag.
pub fn gradients(s: String) -> String {
    if !s.contains(GRADIENT) {
        return s.replace(GRADIENT_END, "");
    }
    let mut out = String::with_capacity(s.len() * 4);
    let mut rest = &*s;
    // what counted before the gradient
    let (mut color, mut styles) = (String::new(), String::new());
    while let Some(start) = rest.find(GRADIENT) {
        let (before, tail) = rest.split_at(start);
        let mut b = before;
        while !b.is_empty() {
            let (p, _) = piece(b);
            follow(p, &mut color, &mut styles);
            b = &b[p.len()..];
        }
        out += before;
        let (head, tail) = tail.split_at(piece(tail).0.len());
        let colors: Vec<u32> = head.trim_matches([GRADIENT, MIDDLE]).split(':').filter_map(|c| u32::from_str_radix(c, 16).ok()).collect();
        // the next gradient ends this one
        let end = tail.find([GRADIENT, GRADIENT_END]).unwrap_or(tail.len());
        let (inside, after) = tail.split_at(end);
        rest = after.strip_prefix(GRADIENT_END).unwrap_or(after);
        if colors.is_empty() {
            out += inside;
            continue;
        }
        let mut letters = 0;
        let mut i = inside;
        while !i.is_empty() {
            let (p, letter) = piece(i);
            letters += usize::from(letter);
            i = &i[p.len()..];
        }
        let steps = letters.clamp(1, STEPS);
        let (mut own, mut own_styles) = (String::new(), styles.clone());
        let (mut n, mut last) = (0, None);
        let mut i = inside;
        while !i.is_empty() {
            let (p, letter) = piece(i);
            i = &i[p.len()..];
            if p.starts_with('§') {
                follow(p, &mut own, &mut own_styles);
                if p == "§r" {
                    out += p;
                }
                // written with the next letter
                last = None;
                continue;
            }
            if letter {
                let step = n * steps / letters;
                n += 1;
                // spaces need no colour, unless there is a line through or below them
                if last != Some(step) && (!p.trim().is_empty() || own_styles.contains(['m', 'n'])) {
                    last = Some(step);
                    if own.is_empty() {
                        out += &format!("§#{:06x}", mix(&colors, step as f64 / (steps.max(2) - 1) as f64));
                    } else {
                        out += &own;
                    }
                    out += &own_styles;
                }
            }
            out += p;
        }
        // on as before
        out += "§r";
        out += &color;
        out += &styles;
    }
    out += rest;
    out.replace(GRADIENT_END, "")
}
/// Keeps in mind which colour and styles count.
fn follow(code: &str, color: &mut String, styles: &mut String) {
    let Some(c) = code.strip_prefix('§').and_then(|c| c.chars().next()) else { return };
    match c {
        'k'..='o' if !styles.contains(code) => *styles += code,
        'k'..='o' => {}
        'r' => (color.clear(), styles.clear()).0,
        _ => {
            styles.clear();
            *color = code.into();
        }
    }
}
fn tag_of(tag: &str, open: &mut bool) -> Option<String> {
    if let Some(rgb) = color(tag) {
        return Some(color_code(rgb));
    }
    let low = tag.to_lowercase();
    if let Some(s) = STYLES.iter().find(|s| s.0 == low) {
        return Some(if s.1 == 'r' { format!("{GRADIENT_END}§r") } else { format!("§{}", s.1) });
    }
    if low == "newline" || low == "nl" || low == "br" {
        return Some("\n".into());
    }
    if low == "rainbow" {
        return Some(start_of(&RAINBOW));
    }
    if let Some(end) = low.strip_prefix('/') {
        if ["gradient", "rainbow"].contains(&end) {
            return Some(GRADIENT_END.into());
        }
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
    if name.eq_ignore_ascii_case("gradient") {
        let colors: Option<Vec<u32>> = value.split([':', ',']).map(color).collect();
        return Some(start_of(&colors.filter(|c| c.len() > 1)?));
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
            OPEN | GRADIENT => while chars.next().is_some_and(|c| c != MIDDLE) {},
            CLOSE | LITERAL | GRADIENT_END => {}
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
    fn gradient_tags() {
        assert_eq!(format("&l<gradient:#ff0000:#0000ff>abc</gradient>d"), "§l§#ff0000§la§#800080§lb§#0000ff§lc§r§ld");
        assert_eq!(format("<gradient:red:blue>a b"), "§#ff5555a §#5555ffb§r");
        assert_eq!(format("&a<gradient:#000000,#0000ff,#ffffff>abc</gradient>&bd"), "§a§#000000a§#0000ffb§#ffffffc§r§a§bd");
        // a style from here on, and a colour of its own until its end
        assert_eq!(format("<gradient:#000000:#000003>a&lb<red>c</red>d</gradient>"), "§#000000a§#000001§lb§cc§r§#000003d§r");
        // a reset stops it, also with what counted before
        assert_eq!(format("&a&l<gradient:#000000:#000001>ab&rcd"), "§a§l§#000000§la§#000001§lb§r§a§l§rcd");
        assert_eq!(format("<rainbow>a<reset>b</rainbow>c&r"), "§#ff5555a§r§rbc§r");
        // the start of a clickable part isn't text
        let t = format("<gradient:#000000:#000001>a<cmd:/x>b</cmd></gradient>");
        assert_eq!(t, "§#000000a\u{E000}{\"command\":\"/x\"}\u{E001}§#000001b\u{E002}§r");
        assert_eq!(format("a</gradient>b<gradient:red>c<gradient:what:red>d"), "ab<gradient:red>c<gradient:what:red>d");
        assert_eq!(uncolored(&format("<rainbow>Hi é 🎃</rainbow>!")), "Hi é 🎃!");
        assert_eq!(uncolored(&marked("<rainbow>Hi</rainbow>!")), "Hi!");
        assert_eq!(format("<gradient:red:blue></gradient>"), "§r");
        assert!(format(&format!("<rainbow>{}", "x".repeat(10_000))).len() < 12_000);
        // broken marks, as someone could send them
        for t in ["\u{E004}", "\u{E005}", "a\u{E004}zz\u{E001}b", "\u{E004}\u{E001}§", "\u{E004}ff:0\u{E001}§#é\u{E000}", "\u{E004}ffffffff\u{E001}a§"] {
            gradients(t.into());
        }
    }
    #[test]
    fn clickable() {
        let t = format("<cmd:/spawn>Go<tooltip:&aX>here");
        assert_eq!(t, "\u{E000}{\"command\":\"/spawn\"}\u{E001}Go\u{E002}\u{E000}{\"hover\":\"§aX\"}\u{E001}here\u{E002}");
        assert_eq!(uncolored(&t), "Gohere");
    }
}
