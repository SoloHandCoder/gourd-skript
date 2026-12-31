//! Small helpers for lists, numbers, text, dates and cooldowns, which scripts otherwise write again and again.
use super::language::order;
use crate::host;
use crate::run::{C, VARS, work};
use crate::syntax::{Many, Mode, Table};
use crate::text::{color_code, piece, uncolored};
use crate::types::*;
use crate::value::{Vals, Value, date_parts, equal, number};

const DAY: i64 = 86_400_000;

/// Comes before the plain `indices of`, which would take it for a list called `the highest 10 values of ...`.
pub fn leaders(t: &mut Table) {
    fn best(c: &mut C, n: usize, list: usize) -> Vec<String> {
        let low = c.tag("low");
        let Some(e) = c.expr(list) else { return vec![] };
        let mut all = c.run.pairs_of(&e);
        work(all.len() as u32 / 4);
        all.sort_by(|a, b| if low { order(&a.1, &b.1) } else { order(&b.1, &a.1) });
        all.into_iter().take(n).map(|p| p.0.to_string()).collect()
    }
    t.expression(&["[the] index of [the] (highest|biggest|low:(lowest|smallest)) value (of|in) %objects%"], TEXT, Many::One, "Which entry of a list variable has the highest or lowest value: who has won.", "broadcast \"%index of the highest value of {points::*}% has won!\"", |c| best(c, 1, 0).pop());
    t.expression(&["[the] indices of [the] (highest|biggest|low:(lowest|smallest)) %number% values (of|in) %objects%"], TEXT, Many::Many, "Which entries of a list variable have the highest or lowest values, the best one first. All that a leaderboard needs.", "loop indices of the highest 10 values of {kills::*}:\n    send \"%loop-value%: %{kills::%loop-value%}%\"", |c| {
        let n = count(c, 0, 1);
        best(c, n, 1)
    });
}
pub fn rows(t: &mut Table) {
    lists(t);
    numbers(t);
    texts(t);
    dates(t);
    cooldowns(t);
    functions(t);
}
fn count(c: &mut C, slot: usize, other: usize) -> usize {
    c.num(slot).map_or(other, |n| n.max(1.0) as usize)
}
/// As it is now: slots and blocks can change later.
fn fixed(v: Value) -> Value {
    match v {
        Value::Slot(..) | Value::Block(..) => v.item().map_or(v, Value::Item),
        v => v,
    }
}

fn lists(t: &mut Table) {
    t.group("Lists");
    t.effect(&["insert %objects% at [the] (start|end:end) of %objects%", "insert %objects% at [the] position %number% (of|in) %objects%"], "Puts something between the values of a list variable, which gets new numbers. 1 is the first place.", "insert \"stone\" at position 2 of {list::*}", |c| {
        let slot = if c.pattern() == 0 { 1 } else { 2 };
        let (new, mut all, e) = (c.vals(0), c.vals(slot), c.expr(slot)?);
        let at = if c.pattern() == 1 { count(c, 1, 1) - 1 } else if c.tag("end") { all.len() } else { 0 };
        let rest = all.drain(at.min(all.len())..).collect::<Vals>();
        c.run.change_to(Mode::Set, &e, all.into_iter().chain(new).chain(rest).collect(), true);
        Some(())
    });
    t.effect(&["swap [the] [values of] %objects% (with|and) %objects%"], "Each one gets what the other one had: variables, lists, blocks or slots of a menu.", "swap {_a} with {_b}", |c| {
        let (a, b): (Vals, Vals) = (c.vals(0).into_iter().map(fixed).collect(), c.vals(1).into_iter().map(fixed).collect());
        for (slot, new) in [(0, b), (1, a)] {
            let e = c.expr(slot)?;
            c.run.change_to(if new.is_empty() { Mode::Delete } else { Mode::Set }, &e, new, true);
        }
        Some(())
    });
    t.expression(&["page %number% of %objects% [with %-number% [(entries|values|lines)] (per|on each|on a) page]"], ANY, Many::Many, "A part of a long list, 10 values if nothing else is said. For lists in chat and menus with several pages.", "send page 2 of {warps::*} with 8 per page", |c| {
        let (n, size) = (c.num(0).unwrap_or(1.0), count(c, 2, 10));
        if n < 1.0 {
            return vec![];
        }
        c.vals(1).into_iter().skip((n as usize - 1).saturating_mul(size)).take(size).collect::<Vec<_>>()
    })
    .like(1);
    t.expression(&["[the] page count of %objects% [with %-number% [(entries|values|lines)] (per|on each|on a) page]"], NUM, Many::One, "How many pages a list needs; an empty list has one.", "send \"Page 1 of %page count of {warps::*} with 8 per page%\"", |c| {
        let size = count(c, 1, 10);
        c.vals(0).len().div_ceil(size).max(1)
    });
    t.expression(&["[the] (highest|biggest|low:(lowest|smallest)) %number% values (of|in) %objects%"], ANY, Many::Many, "The highest or lowest values of a list, sorted.", "send \"Best times: %the lowest 3 values of {times::*}%\"", |c| {
        let (n, low) = (count(c, 0, 1), c.tag("low"));
        let mut all = c.vals(1).into_vec();
        work(all.len() as u32 / 4);
        all.sort_by(|a, b| if low { order(a, b) } else { order(b, a) });
        all.truncate(n);
        all
    })
    .like(1);
    t.expression(&["every %number%(st|nd|rd|th) (value|element) (of|in) %objects%"], ANY, Many::Many, "Only some values of a list, always with the same distance.", "loop every 2nd value of {players::*}:\n    add loop-value to {red team::*}", |c| {
        let n = count(c, 0, 1);
        c.vals(1).into_iter().skip(n - 1).step_by(n).collect::<Vec<_>>()
    })
    .like(1);
    t.expression(&["[the] common (values|elements) of %objects% and %objects%"], ANY, Many::Many, "What is in both lists.", "set {_both::*} to common values of {friends::a::*} and {friends::b::*}", |c| {
        let b = c.vals(1);
        c.vals(0).into_iter().filter(|a| work(b.len() as u32 / 16) && b.iter().any(|b| equal(a, b) == Some(true))).collect::<Vec<_>>()
    })
    .like(0);
    t.expression(&["[the] most common (value|element) (of|in) %objects%"], ANY, Many::One, "What a list has most often. The first one counts if several do.", "send \"%most common value of {votes::*}% wins\"", |c| {
        let all = c.vals(0);
        let mut seen: Vec<(Value, usize)> = vec![];
        for v in all {
            if !work(seen.len() as u32 / 16) {
                break;
            }
            match seen.iter_mut().find(|s| equal(&s.0, &v) == Some(true)) {
                Some(s) => s.1 += 1,
                None => seen.push((v, 1)),
            }
        }
        // max_by_key would take the last one
        seen.into_iter().rev().max_by_key(|s| s.1).map(|s| s.0)
    })
    .like(0);
    t.expression(&["[the] number of times %object% (is|appears|occurs) in %objects%"], NUM, Many::One, "How often a list has a value.", "send \"%number of times \"red\" is in {votes::*}% votes for red\"", |c| {
        let Some(v) = c.one(0) else { return 0 };
        c.vals(1).iter().filter(|x| equal(x, &v) == Some(true)).count()
    });
    t.expression(&["%objects% shifted by %number%"], ANY, Many::As(0), "The list goes round: with 1 the last value becomes the first, with -1 the first one becomes the last.", "set {turns::*} to {turns::*} shifted by -1", |c| {
        let mut all = c.vals(0).into_vec();
        if !all.is_empty() {
            let by = (c.num(1).unwrap_or(0.0) as i64).rem_euclid(all.len() as i64) as usize;
            all.rotate_right(by);
        }
        all
    })
    .like(0);
    t.expression(&["[a] random (value|element) [out] of %objects% weighted by %numbers%"], ANY, Many::One, "One value by chance, where some come more often: each one has a number, and twice the number means twice as often. Good for crates and lucky blocks.", "give player random value of diamond, iron ingot and dirt weighted by 1, 10 and 50", |c| {
        let all = c.vals(0);
        let weights: Vec<f64> = c.vals(1).iter().filter_map(Value::num).map(|n| if n.is_finite() { n.max(0.0) } else { 0.0 }).collect();
        let sum: f64 = weights.iter().take(all.len()).sum();
        let mut at = host::random_f64() * sum;
        all.into_iter().zip(weights).find(|(_, w)| {
            at -= w;
            *w > 0.0 && at < 0.0
        }).map(|v| v.0)
    })
    .like(0);
}

fn roman(mut n: i64) -> Option<String> {
    if !(1..4000).contains(&n) {
        return None;
    }
    let mut out = String::new();
    for (v, s) in [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
        while n >= v {
            out += s;
            n -= v;
        }
    }
    Some(out)
}
/// 1500 is 1.5k.
fn short(n: f64) -> String {
    let units = [(1e15, "Q"), (1e12, "T"), (1e9, "B"), (1e6, "M"), (1e3, "k")];
    let Some((by, name)) = units.into_iter().find(|u| n.abs() >= u.0) else { return number(n) };
    // cut, not rounded: 999999 isn't 1000k
    number((n / by * 10.0).trunc() / 10.0) + name
}
/// 1h 5m 3s
fn short_span(ms: i64) -> String {
    let mut s = ms / 1000;
    let mut out = vec![];
    for (by, name) in [(86400, "d"), (3600, "h"), (60, "m"), (1, "s")] {
        if s >= by {
            out.push(format!("{}{name}", s / by));
            s %= by;
        }
    }
    if out.is_empty() { "0s".into() } else { out.join(" ") }
}
fn numbers(t: &mut Table) {
    t.group("Numbers and chance");
    t.expression(&["(numbers|integers) from %number% to %number% in steps of %number%"], NUM, Many::Many, "Numbers with the same distance between them, also downwards.", "loop numbers from 100 to 0 in steps of 25:\n    send \"%loop-value%\"", |c| {
        let (Some(a), Some(b), Some(step)) = (c.num(0), c.num(1), c.num(2)) else { return vec![] };
        let steps = ((b - a) / step).abs();
        if !steps.is_finite() {
            return vec![];
        }
        let step = step.abs() * (b - a).signum();
        // a little more, because 0.1 can't be written exactly
        (0..=(steps + 1e-9).min(100_000.0) as u32).map(|i| a + step * f64::from(i)).collect::<Vec<_>>()
    });
    t.expression(&["%numbers% (as|in) roman [(numeral|number)[s]]"], TEXT, Many::As(0), "Roman numerals, from 1 to 3999.", "send \"Sharpness %4 as roman numeral%\"", |c| c.vals(0).iter().filter_map(Value::num).map(|n| roman(n as i64).unwrap_or_else(|| number(n))).collect::<Vec<_>>());
    t.expression(&["%numbers% as [an] ordinal [number]"], TEXT, Many::As(0), "1st, 2nd, 3rd and so on.", "broadcast \"%player% finished %{_place} as ordinal%!\"", |c| {
        c.vals(0)
            .iter()
            .filter_map(Value::num)
            .map(|n| {
                let end = match (n.abs() as i64 % 100, n.abs() as i64 % 10) {
                    (11..=13, _) => "th",
                    (_, 1) => "st",
                    (_, 2) => "nd",
                    (_, 3) => "rd",
                    _ => "th",
                };
                format!("{}{end}", number(n.trunc()))
            })
            .collect::<Vec<_>>()
    });
    t.expression(&["%numbers/timespans% in short [form]"], TEXT, Many::As(0), "Big numbers as 1.5k or 2M, times as 1h 5m 3s.", "set line 1 of player's sidebar to \"&6%player's balance in short form%\"", |c| {
        c.vals(0).iter().filter_map(|v| if let Value::Span(s) = v { Some(short_span(*s)) } else { v.num().map(short) }).collect::<Vec<_>>()
    });
    t.expression(&["%numbers% with [at least] %number% digits"], TEXT, Many::As(0), "Zeros in front, so that all numbers have the same length.", "send \"Ticket %{_n} with 4 digits%\"", |c| {
        let n = count(c, 1, 1).min(100);
        c.vals(0)
            .iter()
            .filter_map(Value::num)
            .map(|v| {
                let s = number(v.abs());
                let whole = s.split('.').next().unwrap_or("").len();
                format!("{}{}{s}", if v < 0.0 { "-" } else { "" }, "0".repeat(n.saturating_sub(whole)))
            })
            .collect::<Vec<_>>()
    });
    t.check(&["%numbers% {is} [an] (even|odd:odd) [number[s]]"], "Can it be divided by 2?", "if player's level is even:\n    give player an emerald", |v, c| v.num().is_some_and(|n| n.rem_euclid(2.0) == if c.tag("odd") { 1.0 } else { 0.0 }));
    t.check(&["%numbers% {is} [a] whole [number[s]]"], "Has it nothing after the point? Good for amounts that players type.", "if {_amount} is not a whole number:\n    send \"&cOnly whole numbers, please\"", |v, _| v.num().is_some_and(|n| n.is_finite() && n.fract() == 0.0));
    t.condition(&["[a] %number% (in|out of) %number% chance"], "True by chance: 1 in 100 is the same as `chance of 1%`.", "on break of stone:\n    a 1 in 50 chance:\n        drop diamond at block", |c| match (c.num(0), c.num(1)) {
        (Some(a), Some(b)) if b > 0.0 => host::random_f64() * b < a,
        _ => false,
    });
}

/// How wide a letter is in chat, in pixels with the space after it.
fn width(c: char) -> usize {
    match c {
        'i' | '!' | ',' | '.' | ':' | ';' | '|' | '\'' => 2,
        'l' | '`' => 3,
        'I' | 't' | ' ' | '[' | ']' | '"' | '*' | '(' | ')' | '{' | '}' => 4,
        'f' | 'k' | '<' | '>' => 5,
        '@' | '~' => 7,
        _ => 6,
    }
}
/// The parts of a text: what isn't a letter, and letters one by one.
fn pieces(mut s: &str) -> impl Iterator<Item = (&str, bool)> {
    std::iter::from_fn(move || {
        if s.is_empty() {
            return None;
        }
        let p = piece(s);
        s = &s[p.0.len()..];
        Some(p)
    })
}
fn centred(s: &str, pixels: usize) -> String {
    let (mut wide, mut bold) = (0, false);
    for (p, letter) in pieces(s) {
        match p {
            "§l" => bold = true,
            // other styles change nothing, a colour ends them
            p if p.starts_with('§') && !["§k", "§m", "§n", "§o"].contains(&p) => bold = false,
            _ if letter => wide += p.chars().map(width).sum::<usize>() + usize::from(bold),
            _ => {}
        }
    }
    " ".repeat(pixels.saturating_sub(wide) / 2 / width(' ')) + s
}
const SMALL: &str = "ᴀʙᴄᴅᴇꜰɢʜɪᴊᴋʟᴍɴᴏᴘǫʀꜱᴛᴜᴠᴡxʏᴢ";
fn small(s: &str) -> String {
    pieces(s)
        .map(|(p, letter)| match p.bytes().next() {
            Some(b) if letter && b.is_ascii_alphabetic() => SMALL.chars().nth((b.to_ascii_lowercase() - b'a') as usize).map_or_else(|| p.to_owned(), String::from),
            _ => p.to_owned(),
        })
        .collect()
}
/// Lines of at most so many letters. Colours go on in the next line.
fn wrapped(s: &str, most: usize) -> Vec<String> {
    let mut out = vec![];
    for line in s.split('\n') {
        let (mut now, mut len, mut codes) = (String::new(), 0, String::new());
        for word in line.split(' ') {
            let letters = uncolored(word).chars().count();
            if len > 0 && len + 1 + letters > most {
                out.push(std::mem::replace(&mut now, codes.clone()));
                len = 0;
            }
            if len > 0 {
                now.push(' ');
                len += 1;
            }
            for (p, letter) in pieces(word) {
                // a word that is too long for a line is cut
                if letter && len >= most {
                    out.push(std::mem::replace(&mut now, codes.clone()));
                    len = 0;
                }
                if p.starts_with('§') {
                    if !["§k", "§l", "§m", "§n", "§o"].contains(&p) {
                        codes.clear();
                    }
                    codes += p;
                }
                now += p;
                len += usize::from(letter);
            }
        }
        out.push(now);
    }
    out
}
fn has_link(s: &str) -> bool {
    let s = uncolored(s).to_lowercase();
    s.split_whitespace().any(|w| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric());
        if w.starts_with("http://") || w.starts_with("https://") || w.starts_with("www.") {
            return true;
        }
        let host = w.split(['/', ':', '?']).next().unwrap_or("");
        let parts: Vec<&str> = host.split('.').collect();
        let numbers = parts.len() == 4 && parts.iter().all(|p| p.parse::<u8>().is_ok());
        const ENDS: [&str; 26] = ["com", "net", "org", "gg", "io", "eu", "de", "uk", "us", "fr", "nl", "pl", "ru", "me", "tv", "co", "xyz", "info", "link", "club", "online", "site", "shop", "store", "fun", "pro"];
        numbers || parts.len() > 1 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-')) && ENDS.contains(&parts[parts.len() - 1])
    })
}
fn each(c: &mut C, slot: usize, f: impl Fn(&str) -> String) -> Vec<String> {
    c.texts(slot).iter().map(|t| f(t)).collect()
}
fn texts(t: &mut Table) {
    t.group("Text");
    t.expression(
        &["[a] progress bar (of|for) %number% [out] of %number% [with %-number% [(symbols|parts|bars)]] [(in|with) %-color% and %-color%] [using %-text%]"],
        TEXT,
        Many::One,
        "A bar made of symbols, for the action bar, a sidebar or a name. It has 20 symbols, green for what is done and gray for the rest, if nothing else is said.",
        "send action bar \"%progress bar of player's health out of 10 with 10 symbols in red and dark gray using \"❤\"%\"",
        |c| {
            let (n, of, size) = (c.num(0)?, c.num(1)?, count(c, 2, 20).min(200));
            let mut color = |slot, other| if let Some(Value::Color(rgb)) = c.one(slot) { rgb } else { other };
            let (on, off) = (color(3, 0x55FF55), color(4, 0xAAAAAA));
            let symbol = c.text(5).unwrap_or_else(|| "|".into());
            if symbol.len() > 200 {
                return None;
            }
            let part = if of > 0.0 { (n / of).clamp(0.0, 1.0) } else { 0.0 };
            // full only if it really is
            let done = (part * size as f64 + 1e-9).floor() as usize;
            Some(format!("{}{}{}{}", color_code(on), symbol.repeat(done), color_code(off), symbol.repeat(size - done)))
        },
    );
    t.expression(&["(centred|centered) %texts%", "%texts% (centred|centered) [in chat]"], TEXT, Many::As(0), "With spaces in front, so that it stands in the middle of the chat. It is right for the usual size of the chat.", "send centred \"&6&lWELCOME\" to player", |c| each(c, 0, |t| centred(t, 320)));
    t.expression(&["%texts% in small (caps|capitals|letters)", "small caps %texts%"], TEXT, Many::As(0), "Letters that look like small capitals.", "set title of player's sidebar to \"&e%\"my server\" in small caps%\"", |c| each(c, 0, small));
    t.expression(&["%texts% wrapped (at|after) %number% [(characters|letters)]"], TEXT, Many::Many, "Makes several lines of a long text, without cutting words. Good for the lore of items.", "set lore of player's tool to {_story} wrapped after 30 characters", |c| {
        let n = count(c, 1, 40);
        c.texts(0).iter().flat_map(|t| wrapped(t, n)).collect::<Vec<_>>()
    });
    t.expression(&["%texts% shortened to %number% [(characters|letters)] [with %-text%]"], TEXT, Many::As(0), "Cuts a text that is too long and puts three dots or something else at its end.", "send \"%message shortened to 20 characters%\"", |c| {
        let (n, end) = (count(c, 1, 20), c.text(2).unwrap_or_else(|| "...".into()));
        each(c, 0, |t| {
            if uncolored(t).chars().count() <= n {
                return t.to_owned();
            }
            let mut left = n.saturating_sub(uncolored(&end).chars().count());
            let mut out = String::new();
            for (p, letter) in pieces(t) {
                if letter && left == 0 {
                    break;
                }
                left -= usize::from(letter);
                out += p;
            }
            out + &end
        })
    });
    t.expression(&["%texts% (padded|filled up) to %number% [(characters|letters)] [with %-text%] [left:on the left]"], TEXT, Many::As(0), "Adds spaces or something else until the text is long enough, at its end or on the left.", "send \"%{_name} padded to 12 characters with \".\"%%{_price}%\"", |c| {
        let (n, with, left) = (count(c, 1, 1).min(1000), c.text(2).unwrap_or_else(|| " ".into()), c.tag("left"));
        each(c, 0, |t| {
            let more: String = with.chars().cycle().take(if with.is_empty() { 0 } else { n.saturating_sub(uncolored(t).chars().count()) }).collect();
            if left { more + t } else { t.to_owned() + &more }
        })
    });
    t.expression(&["[the] occurrences of %text% in %texts%"], NUM, Many::One, "How often a text stands in another one. Upper and lower case are the same.", "if occurrences of \"!\" in message > 5:\n    cancel event", |c| {
        let what = c.text(0).unwrap_or_else(|| "".into()).to_lowercase();
        if what.is_empty() { 0 } else { c.texts(1).iter().map(|t| t.to_lowercase().matches(&what).count()).sum::<usize>() }
    });
    t.expression(&["[the] part of %text% (before|after:after) [last:the last] %text%"], TEXT, Many::One, "The text up to something, or from there on. Not set if it isn't in the text.", "set {_name} to part of arg-1 before \":\"", |c| {
        let (t, what) = (c.text(0)?, c.text(1)?);
        let parts = if c.tag("last") { t.rsplit_once(&*what) } else { t.split_once(&*what) }?;
        Some(if c.tag("after") { parts.1 } else { parts.0 }.to_owned())
    });
    t.expression(&["[the] words of %texts%", "%texts%'[s] words"], TEXT, Many::Many, "The words of a text as a list.", "loop words of message:\n    if {swear words::*} contains loop-value:\n        cancel event", |c| c.texts(0).iter().flat_map(|t| t.split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect::<Vec<_>>());
    t.expression(&["[the] share of capital letters in %text%"], NUM, Many::One, "How many of the letters are capitals, from 0 to 100. Against people who shout.", "if share of capital letters in message > 70:\n    set message to message in lower case", |c| {
        let t = uncolored(&c.text(0)?);
        let all = t.chars().filter(|c| c.is_alphabetic()).count();
        Some(if all == 0 { 0.0 } else { t.chars().filter(|c| c.is_uppercase()).count() as f64 * 100.0 / all as f64 })
    });
    t.check(&["%texts% (contain[s]|{has}|not:(doesn't|does not|don't|do not) contain) [a] (link|web address|url)[s]"], "Is there a web address or the address of a server in it?", "on chat:\n    if message contains a link:\n        cancel event\n        send \"&cNo links, please\"", |v, _| has_link(&v.show()));
    t.check(&["%texts% {is} [all] [in] (upper|lower:lower) case"], "Are all of its letters big, or small?", "if message is in upper case:\n    send \"Don't shout\"", |v, c| {
        let t = uncolored(&v.show());
        let mut letters = t.chars().filter(|c| c.is_alphabetic()).peekable();
        letters.peek().is_some() && letters.all(|l| if c.tag("lower") { l.is_lowercase() } else { l.is_uppercase() })
    });
}

fn zone() -> i64 {
    (crate::value::TIME_ZONE.get() * 3_600_000.0) as i64
}
/// Days since 1970 where the server is.
fn day_of(ms: i64) -> i64 {
    (ms + zone()).div_euclid(DAY)
}
/// Monday is 0.
fn weekday(ms: i64) -> usize {
    (day_of(ms) + 3).rem_euclid(7) as usize
}
fn day_of_year(ms: i64) -> i64 {
    let (y, m, d, ..) = date_parts(ms);
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let before = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][(m as usize - 1).min(11)];
    before + i64::from(d) + i64::from(leap && m > 2)
}
const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
fn date(v: &Value) -> Option<i64> {
    if let Value::Date(d) = v { Some(*d) } else { None }
}
fn dates(t: &mut Table) {
    t.group("Time and dates");
    t.expression(
        &["[the] (year:year|month:month|week:day of [the] week|days:day of [the] year|hour:hour|minute:minute|second:second|day [of [the] month]) of [the] [date] %dates%"],
        NUM,
        Many::As(0),
        "One part of a date as a number. The week begins with Monday, which is 1.",
        "if hour of now is between 8 and 12:\n    send \"Good morning\"",
        |c| {
            let part = ["year", "month", "week", "days", "hour", "minute", "second"].into_iter().find(|t| c.tag(t)).unwrap_or("day");
            c.vals(0)
                .iter()
                .filter_map(date)
                .map(|ms| {
                    let (y, m, d, h, min, s, _) = date_parts(ms);
                    match part {
                        "year" => y,
                        "month" => m.into(),
                        "week" => weekday(ms) as i64 + 1,
                        "days" => day_of_year(ms),
                        "hour" => h.into(),
                        "minute" => min.into(),
                        "second" => s.into(),
                        _ => d.into(),
                    }
                })
                .map(|n| n as f64)
                .collect::<Vec<_>>()
        },
    );
    t.expression(&["[the] (month:month|(weekday|day)) name of %dates%"], TEXT, Many::As(0), "The name of the day of the week or of the month.", "send \"Have a nice %day name of now%!\"", |c| {
        let month = c.tag("month");
        c.vals(0).iter().filter_map(date).map(|ms| if month { MONTHS[(date_parts(ms).1 as usize - 1).min(11)] } else { WEEKDAYS[weekday(ms)] }).collect::<Vec<_>>()
    });
    t.expression(&["[the] (start|beginning) of [the] (day|week:week|month:month|year:year|hour:hour) [of %-date%]"], DATE, Many::One, "The first moment of a day, week, month, year or hour, of now or of another date. The week begins with Monday.", "if {last reward::%player%} < start of the day:\n    send \"&aA new reward waits for you!\"", |c| {
        let ms = if c.has(0) { date(&c.one(0)?)? } else { host::unix_ms() };
        if c.tag("hour") {
            return Some(Value::Date((ms + zone()).div_euclid(3_600_000) * 3_600_000 - zone()));
        }
        let back = if c.tag("week") {
            weekday(ms) as i64
        } else if c.tag("month") {
            i64::from(date_parts(ms).2) - 1
        } else if c.tag("year") {
            day_of_year(ms) - 1
        } else {
            0
        };
        Some(Value::Date((day_of(ms) - back) * DAY - zone()))
    });
    t.expression(&["%timespans% as [a] (clock|watch:(stopwatch|race time))"], TEXT, Many::As(0), "A time as a clock shows it, such as 1:05 or 1:02:09. The stopwatch adds hundredths: 1:05.32.", "send action bar \"%time since {start::%player%} as clock%\"", |c| {
        let exact = c.tag("watch");
        c.vals(0)
            .iter()
            .filter_map(|v| if let Value::Span(s) = v { Some(*s) } else { None })
            .map(|ms| {
                let s = ms / 1000;
                let clock = if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) };
                if exact { format!("{clock}.{:02}", ms % 1000 / 10) } else { clock }
            })
            .collect::<Vec<_>>()
    });
    t.check(&["%dates% {is} (today|back:yesterday|next:tomorrow)"], "On which day is a date? A day begins at midnight.", "if {last reward::%player%} is today:\n    send \"Come back tomorrow\"", |v, c| {
        let by = i64::from(c.tag("next")) - i64::from(c.tag("back"));
        date(v).is_some_and(|d| day_of(d) == day_of(host::unix_ms()) + by)
    });
    t.check(&["%dates% {is} (on|at) [a|the] weekend"], "Is it Saturday or Sunday?", "if now is on the weekend:\n    broadcast \"Double coins!\"", |v, _| date(v).is_some_and(|d| weekday(d) > 4));
    t.condition(&["%date% {is} on the same day as %date%"], "Are two dates on the same day?", "if now is on the same day as {birthday}:\n    broadcast \"Happy birthday!\"", |c| {
        let days: Vec<_> = [0, 1].into_iter().filter_map(|n| date(&c.one(n)?)).map(day_of).collect();
        days.len() == 2 && days[0] == days[1]
    });
}

/// Kept in a variable, so that it stays when the server restarts.
fn cooldown(name: &str, p: &Value) -> String {
    format!("cooldown::{}::{}", uncolored(name).to_lowercase(), p.key().to_lowercase())
}
fn left(name: &str, p: &Value) -> i64 {
    let key = cooldown(name, p);
    match VARS.with_borrow(|v| v.get(&key).cloned()) {
        Some(Value::Date(end)) if end > host::unix_ms() => end - host::unix_ms(),
        // it's over, so nobody needs it any more
        Some(_) => {
            VARS.with_borrow_mut(|v| v.set(&key, None));
            0
        }
        None => 0,
    }
}
fn start(name: &str, p: &Value, ms: i64) {
    let end = (ms > 0).then(|| Value::Date(host::unix_ms().saturating_add(ms)));
    VARS.with_borrow_mut(|v| v.set(&cooldown(name, p), end));
}
fn cooldowns(t: &mut Table) {
    t.group("Cooldowns");
    t.effect(&["start [a|the] cooldown %text% (of|with) %timespan% for %players%", "put %players% on cooldown [for] %text% for %timespan%"], "Remembers that a player has to wait. You choose the name; each player has a time of their own for it. It goes on when the server restarts, because it is kept in {cooldown::name::uuid}.", "start cooldown \"kit\" of 5 minutes for player", |c| {
        let (name, time, who) = if c.pattern() == 0 { (0, 1, 2) } else { (1, 2, 0) };
        let (name, ms) = (c.text(name)?, c.span(time)?);
        c.vals(who).iter().for_each(|p| start(&name, p, ms));
        Some(())
    });
    t.effect(&["end [the] cooldown %text% (of|for) %players%"], "The player doesn't have to wait any longer.", "end cooldown \"kit\" of player", |c| {
        let name = c.text(0)?;
        c.vals(1).iter().for_each(|p| start(&name, p, 0));
        Some(())
    });
    t.check(&["%players% {is} on cooldown [for] %text%", "%players% {has} [a] cooldown %text%"], "Does a player still have to wait?", "if player is on cooldown \"kit\":\n    send \"&cWait %cooldown \"kit\" of player%\"\n    stop", |v, c| c.text(1).is_some_and(|n| left(&n, v) > 0));
    t.expression(&["[the] [remaining] cooldown %text% (of|for) %players%"], SPAN, Many::As(1), "How long a player still has to wait. It can be changed.", "remove 10 seconds from cooldown \"kit\" of player", |c| {
        let name = c.text(0).unwrap_or_else(|| "".into());
        c.vals(1).iter().map(|p| Value::Span(left(&name, p))).collect::<Vec<_>>()
    })
    .changed(SPAN, |c, mode, new| {
        let Some(name) = c.text(0) else { return };
        let by: i64 = new.iter().filter_map(|v| if let Value::Span(s) = v { Some(*s) } else { None }).sum();
        for p in c.vals(1) {
            start(&name, &p, match mode {
                Mode::Set => by,
                Mode::Add => left(&name, &p) + by,
                Mode::Remove | Mode::RemoveAll => left(&name, &p) - by,
                Mode::Delete | Mode::Reset => 0,
            });
        }
    });
}

fn functions(t: &mut Table) {
    t.group("Functions that are always there");
    fn n(a: &[Vals], i: usize) -> Option<f64> {
        a.get(i)?.first()?.num()
    }
    fn color(a: &[Vals], i: usize) -> Option<u32> {
        if let Value::Color(c) = a.get(i)?.first()? { Some(*c) } else { None }
    }
    t.function("sign", "n: number", "number", "1 for numbers above 0, -1 below and 0 for 0.", "sign(-5)", |a| n(a, 0).map(|n| if n == 0.0 { 0.0 } else { n.signum() }));
    t.function("cbrt", "n: number", "number", "Cube root.", "cbrt(27)", |a| n(a, 0).map(f64::cbrt));
    t.function("hypot", "a: number, b: number", "number", "The long side of a triangle with a right angle, and the way from one point to another.", "hypot(3, 4)", |a| Some(n(a, 0)?.hypot(n(a, 1)?)));
    t.function("lerp", "from: number, to: number, part: number", "number", "A number between two others: part 0 is the first, 1 the second, 0.5 the middle.", "lerp(10, 20, 0.5)", |a| {
        let (from, to) = (n(a, 0)?, n(a, 1)?);
        Some(from + (to - from) * n(a, 2)?)
    });
    t.function("mapRange", "n: number, from1: number, to1: number, from2: number, to2: number", "number", "Brings a number from one range into another, such as 0 to 20 into 0 to 100.", "mapRange(5, 0, 20, 0, 100)", |a| {
        let (from, to) = (n(a, 1)?, n(a, 2)?);
        (from != to).then(|| Some(n(a, 3)? + (n(a, 0)? - from) / (to - from) * (n(a, 4)? - n(a, 3)?)))?
    });
    t.function("roundTo", "n: number, step: number", "number", "The next number that can be divided by step.", "roundTo(47, 5)", |a| {
        let (n, step) = (n(a, 0)?, n(a, 1)?);
        (step != 0.0).then(|| (n / step).round() * step)
    });
    t.function("percent", "part: number, whole: number", "number", "How many percent of the whole a part is.", "percent(5, 20)", |a| {
        let whole = n(a, 1)?;
        (whole != 0.0).then(|| Some(n(a, 0)? / whole * 100.0))?
    });
    t.function("gcd", "a: number, b: number", "number", "The biggest whole number that divides both.", "gcd(12, 18)", |a| {
        let (mut x, mut y) = (n(a, 0)?.abs().trunc(), n(a, 1)?.abs().trunc());
        while y != 0.0 && x.is_finite() && y.is_finite() {
            (x, y) = (y, x % y);
        }
        Some(x)
    });
    t.function("toBase", "n: number, base: number", "text", "A whole number in another number system: 2 is binary, 16 hexadecimal.", "toBase(255, 16)", |a| {
        let (num, base) = (n(a, 0)?, n(a, 1)?);
        if !(2.0..=36.0).contains(&base) || num.abs() > 9e15 {
            return None;
        }
        let (mut left, base, mut out) = (num.abs() as u64, base as u64, vec![]);
        loop {
            out.push(char::from_digit((left % base) as u32, base as u32)?);
            left /= base;
            if left == 0 {
                break;
            }
        }
        if num < 0.0 {
            out.push('-');
        }
        Some(out.iter().rev().collect::<String>())
    });
    t.function("fromBase", "digits: text, base: number", "number", "Reads a number of another number system.", "fromBase(\"ff\", 16)", |a| {
        let base = n(a, 1)?;
        if !(2.0..=36.0).contains(&base) {
            return None;
        }
        i64::from_str_radix(a[0].first()?.show().trim(), base as u32).ok().map(|n| n as f64)
    });
    t.function("hsv", "hue: number, saturation: number = 100, brightness: number = 100", "color", "A colour by its place in the rainbow: hue goes from 0 (red) to 360, the others from 0 to 100.", "hsv(120)", |a| {
        let (h, s, v) = (n(a, 0)?.rem_euclid(360.0) / 60.0, n(a, 1)?.clamp(0.0, 100.0) / 100.0, n(a, 2)?.clamp(0.0, 100.0) / 100.0);
        if !h.is_finite() {
            return None;
        }
        let part = |k: f64| {
            let k = (k + h) % 6.0;
            ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u32
        };
        Some(Value::Color(part(5.0) << 16 | part(3.0) << 8 | part(1.0)))
    });
    t.function("mixColors", "a: color, b: color, part: number = 0.5", "color", "A colour between two others; with part 0 it is the first, with 1 the second.", "mixColors(red, blue)", |a| Some(Value::Color(crate::text::mix(&[color(a, 0)?, color(a, 1)?], n(a, 2)?.clamp(0.0, 1.0)))));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_forms() {
        assert_eq!([999.0, 1500.0, 999_999.0, -2_000_000.0].map(short), ["999", "1.5k", "999.9k", "-2M"]);
        assert_eq!([0, 63_000, 90_000_000].map(short_span), ["0s", "1m 3s", "1d 1h"]);
        assert_eq!([1, 4, 1994, 0].map(roman), [Some("I".into()), Some("IV".into()), Some("MCMXCIV".into()), None]);
    }
    #[test]
    fn lines() {
        assert_eq!(wrapped("§aHello big §lworld", 9), ["§aHello big", "§a§lworld"]);
        assert_eq!(wrapped("abcdefgh ij", 3), ["abc", "def", "gh", "ij"]);
        assert_eq!(wrapped("a\nb", 9), ["a", "b"]);
        assert_eq!(wrapped("", 9), [""]);
        assert_eq!(small("§aHi 5"), "§aʜɪ 5");
        assert_eq!(SMALL.chars().count(), 26);
        assert_eq!(centred("§aii", 20), "  §aii");
    }
    #[test]
    fn links() {
        for s in ["see https://a.b", "play.cool.net", "1.2.3.4:25565", "§aGo to www.x.y!", "x.gg/abc"] {
            assert!(has_link(s), "{s}");
        }
        for s in ["hello.", "1.5", "a...b", "well.then", "ok.com is ok".trim_start_matches("ok.com")] {
            assert!(!has_link(s), "{s}");
        }
    }
    #[test]
    fn days() {
        // 14 November 2023, a Tuesday
        let ms = 1_700_000_000_000;
        assert_eq!((weekday(ms), day_of_year(ms)), (1, 318));
        assert_eq!(weekday(0), 3);
        // 1 March 2024 comes after a 29 February
        assert_eq!(day_of_year(1_709_251_200_000), 61);
    }
}

