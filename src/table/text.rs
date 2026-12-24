//! Changing and asking about text.
use crate::run::C;
use crate::syntax::{Many, Table};
use crate::text::{color_code, format, uncolored};
use crate::types::*;
use crate::value::{Value, literals};
use std::rc::Rc;

fn each(c: &mut C, slot: usize, f: impl Fn(&str) -> String) -> Vec<String> {
    c.texts(slot).iter().map(|t| f(t)).collect()
}
fn big_start(w: &str, strict: bool) -> String {
    let mut l = w.chars();
    let first: String = l.next().into_iter().flat_map(char::to_uppercase).collect();
    first + &if strict { l.as_str().to_lowercase() } else { l.as_str().to_owned() }
}
/// Places of letters, not of bytes.
fn part(s: &str, from: i64, to: i64) -> String {
    let from = from.max(1) as usize - 1;
    s.chars().skip(from).take((to.max(0) as usize).saturating_sub(from)).collect()
}
/// Replaces without looking at upper and lower case, unless told to.
pub fn replace(s: &str, what: &str, with: &str, exact: bool, first: bool) -> String {
    if what.is_empty() {
        return s.into();
    }
    let most = if first { 1 } else { usize::MAX };
    if exact {
        return s.replacen(what, with, most);
    }
    let what: Vec<char> = what.chars().flat_map(char::to_lowercase).collect();
    let chars: Vec<char> = s.chars().collect();
    let (mut out, mut i, mut done) = (String::new(), 0, 0);
    while i < chars.len() {
        let fits = done < most && i + what.len() <= chars.len() && chars[i..i + what.len()].iter().zip(&what).all(|(a, b)| a.to_lowercase().next() == Some(*b));
        if fits {
            out += with;
            i += what.len();
            done += 1;
        } else {
            out.push(chars[i]);
            i += 1;
        }
        if out.len() > 1 << 20 {
            return String::new();
        }
    }
    out
}
fn regex(s: &str) -> Option<regex_lite::Regex> {
    // patterns that need much memory are refused
    let r = regex_lite::RegexBuilder::new(s).size_limit(200_000).build();
    if let Err(e) = &r {
        crate::server::unknown("regular expression", &e.to_string());
    }
    r.ok()
}

pub fn rows(t: &mut Table) {
    t.group("Text");
    t.note(&["\"text with %expression%\"", "\"\"", "%%"], "Text stands in quotes. Between percent signs is something to put in. Write \"\" for a quote and %% for a percent sign.", "send \"%player% has 100%% \"\"health\"\"\"");
    t.note(&["&a &c &l ...", "<green> <red> <bold> ...", "&#ff8800", "<#ff8800>"], "Colours and styles, as codes, names or any colour. Text that players wrote stays as it is, unless you write `coloured` before it.", "broadcast \"<gold>Hello &lworld\"");
    t.expression(&["(colo[u]red|formatted) %texts%", "(colo[u]r-|format-)%texts%"], TEXT, Many::As(0), "Turns the colour codes in a text, such as &a, into colours.", "broadcast coloured message", |c| each(c, 0, format));
    t.note(&["<gradient:#ff8800:#ffee00>text</gradient>", "<gradient:red:gold:yellow>text</gradient>", "<rainbow>text</rainbow>"], "Lets the colour change from letter to letter, between two or more colours. It stops at `</gradient>` or `</rainbow>`, at &r and at the end of the text. What is put in with % gets it, too. Write styles such as &l in front.", "broadcast \"<gradient:#ff8800:#ffee00>Welcome, %player%!</gradient>\"");
    t.expression(&["%texts% (with|in) [a] [colo[u]r] gradient (from|of|between) %colors% [(to|and) %-color%]", "%texts% (with|in) rainbow [colo[u]rs]"], TEXT, Many::As(0), "The same as the tags `<gradient>` and `<rainbow>`, for colours that are in variables. For more than two write a list.", "send \"Hello\" in gradient from {_a} to {_b}", |c| {
        let mut colors: Vec<u32> = c.vals(1).iter().chain(&c.vals(2)).filter_map(|v| if let Value::Color(rgb) = v { Some(*rgb) } else { None }).collect();
        let rainbow = c.pattern() == 1;
        colors.truncate(50);
        each(c, 0, |t| if rainbow { crate::text::rainbow(t) } else if colors.is_empty() { t.to_owned() } else { crate::text::gradient(t, &colors) })
    });
    t.expression(&["(uncolo[u]red|unformatted|plain|strip[ped]) %texts%", "(un|non)[-](colo[u]red|formatted) %texts%"], TEXT, Many::As(0), "Without colours.", "log uncoloured {_text}", |c| each(c, 0, |t| uncolored(&format(t))));
    t.expression(&["[the] (join|concat[enate]) of %objects% [(with|using|by) %-text%]", "(join|concat[enate]) %objects% [(with|using|by) [[the] delimiter] %-text%]"], TEXT, Many::One, "Makes one text of many.", "send join {members::*} with \", \"", |c| {
        let with = c.text(1).unwrap_or_else(|| ", ".into());
        let all = c.vals(0).iter().map(|v| v.show().to_string()).collect::<Vec<_>>();
        if c.has(1) { all.join(&with) } else { all.concat() }
    });
    t.expression(&["[the] split %text% (at|using|by) [[the] delimiter] %text%", "%text% split (at|using|by) [[the] delimiter] %text%"], TEXT, Many::Many, "Cuts a text into a list.", "set {_words::*} to arg-1 split at \" \"", |c| {
        let (Some(a), Some(b)) = (c.text(0), c.text(1)) else { return vec![] };
        if b.is_empty() { a.chars().map(String::from).collect() } else { a.split(&*b).map(str::to_owned).collect::<Vec<_>>() }
    });
    t.expression(&["[the] length of %texts%", "%texts%'[s] length"], NUM, Many::As(0), "How many letters a text has.", "if length of arg-1 > 16:\n    send \"Too long\"", |c| c.texts(0).iter().map(|t| t.chars().count()).collect::<Vec<_>>());
    t.expression(&["%texts% in (upper:upper|lower)[ ]case", "(upper:upper|lower)[ ]case %texts%", "capitali(s|z)ed upper:%texts%"], TEXT, Many::As(0), "All in big or small letters.", "send player's name in uppercase", |c| {
        let up = c.tag("upper");
        each(c, 0, |t| if up { t.to_uppercase() } else { t.to_lowercase() })
    });
    t.expression(
        &["%texts% in [(lenient|strict:strict)] (proper|title)[ ]case", "[(lenient|strict:strict)] (proper|title)[ ]case %texts%"],
        TEXT,
        Many::As(0),
        "Every word starts with a big letter. With `strict` all other letters become small.",
        "send \"hello world\" in title case",
        |c| {
            let strict = c.tag("strict");
            each(c, 0, |t| t.split_inclusive(char::is_whitespace).map(|w| big_start(w, strict)).collect())
        },
    );
    t.expression(
        &["%texts% in [(lenient|strict:strict)] (camel|pascal:pascal)[ ]case", "%texts% in [(lower:lower|upper:upper|capital:capital|screaming upper:screaming)] (snake:snake|kebab)[ ]case"],
        TEXT,
        Many::As(0),
        "Words written together, as programmers do: helloWorld, HelloWorld, hello_world or hello-world.",
        "send \"hello world\" in snake case",
        |c| {
            let (strict, pascal) = (c.tag("strict"), c.tag("pascal"));
            let (lower, upper, between) = (c.tag("lower"), c.tag("upper") || c.tag("capital"), if c.tag("snake") { "_" } else { "-" });
            if c.pattern() == 1 {
                return each(c, 0, |t| {
                    let t = t.split(' ').collect::<Vec<_>>().join(between);
                    if lower { t.to_lowercase() } else if upper { t.to_uppercase() } else { t }
                });
            }
            each(c, 0, |t| {
                let words = t.split(' ').filter(|w| !w.is_empty()).enumerate();
                words
                    .map(|(n, w)| {
                        if n > 0 || pascal {
                            return big_start(w, strict);
                        }
                        let mut l = w.chars();
                        let first: String = l.next().into_iter().flat_map(char::to_lowercase).collect();
                        first + &if strict { l.as_str().to_lowercase() } else { l.as_str().to_owned() }
                    })
                    .collect()
            })
        },
    );

    t.expression(&["[the] (part|sub[ ](text|string)) of %texts% (between|from) [(ind(ex|ices)|character[s])] %number% (and|to) [(index|character)] %number%"], TEXT, Many::As(0), "A part of a text, by the numbers of its letters.", "send substring of \"Hello\" from 2 to 4", |c| {
        let (a, b) = (c.num(1).unwrap_or(1.0) as i64, c.num(2).unwrap_or(0.0) as i64);
        each(c, 0, |t| part(t, a, b))
    });
    t.expression(&["[the] (first|last:last) [%-number%] character[s] of %texts%"], TEXT, Many::As(1), "The start or end of a text.", "send first 3 characters of player's name", |c| {
        let (n, last) = (c.num(0).unwrap_or(1.0) as i64, c.tag("last"));
        each(c, 1, |t| {
            let len = t.chars().count() as i64;
            if last { part(t, len - n + 1, len) } else { part(t, 1, n) }
        })
    });
    t.expression(&["[the] character[s] (at|number) %numbers% (in|of) %text%", "[the] %number%(st|nd|rd|th) character of %text%"], TEXT, Many::As(0), "Single letters of a text.", "send character at 1 of player's name", |c| {
        let t = c.text(1).unwrap_or_else(|| "".into());
        c.vals(0).iter().filter_map(Value::num).filter_map(|n| t.chars().nth((n as usize).checked_sub(1)?).map(String::from)).collect::<Vec<_>>()
    });
    t.expression(&["%texts% repeated %number% time[s]"], TEXT, Many::As(0), "The same text many times.", "send \"-\" repeated 20 times", |c| {
        let n = c.num(1).unwrap_or(0.0).max(0.0) as usize;
        each(c, 0, |t| if t.len().saturating_mul(n) > 1 << 20 { String::new() } else { t.repeat(n) })
    });
    t.expression(&["%texts% (with|where) [(all|every)] %texts% [(is|are)] replaced (with|by) %text%"], TEXT, Many::As(0), "A text with parts replaced.", "send arg-1 with \"bad\" replaced by \"***\"", |c| {
        let (what, with) = (c.texts(1), c.text(2).unwrap_or_else(|| "".into()));
        each(c, 0, |t| what.iter().fold(t.to_owned(), |t, w| replace(&t, w, &with, false, false)))
    });
    t.effect(
        &["replace [(all|every)|first:[the] first] %texts% in %objects% with %text% [exact:with case sensitivity]", "replace [(all|every)|first:[the] first] %texts% with %text% in %objects% [exact:with case sensitivity]", "(replace [with] regex|regex replace) regex:%texts% (in %objects% with %text%|with %text% in %objects%)"],
        "Replaces text in a variable or in the chat message.",
        "replace all \"duck\" in message with \"****\"",
        |c| {
            let (inside, with) = match c.pattern() {
                0 => (1, 2),
                1 => (2, 1),
                _ if c.has(1) => (1, 2),
                _ => (4, 3),
            };
            let (what, with) = (c.texts(0), c.text(with)?);
            let target = c.expr(inside)?;
            let list: Vec<_> = what.iter().filter(|_| c.tag("regex")).map(|w| regex(w)).collect::<Option<_>>()?;
            let (exact, first) = (c.tag("exact"), c.tag("first"));
            let old = c.vals(inside);
            let new = old.iter().map(|v| match v {
                Value::Text(t) if !list.is_empty() => Value::from(list.iter().fold(t.to_string(), |t, r| r.replace_all(&t, &*with).into_owned())),
                Value::Text(t) => what.iter().fold(t.to_string(), |t, w| replace(&t, w, &with, exact, first)).into(),
                v => v.clone(),
            });
            let new = new.collect();
            c.run.change_to(crate::syntax::Mode::Set, &target, new, true);
            Some(())
        },
    );
    t.expression(&["[the] [first|last:last] (index|position) of %text% in %text%"], NUM, Many::One, "Where a text is in another, 1 is the start.", "set {_i} to index of \"@\" in {_mail}", |c| {
        let (what, t) = (c.text(0)?, c.text(1)?);
        let at = if c.tag("last") { t.rfind(&*what) } else { t.find(&*what) }?;
        Some(t[..at].chars().count() + 1)
    });
    t.expression(&["(nl|new[ ]line|line[ ]break)"], TEXT, Many::One, "Goes on in the next line.", "broadcast \"first line%nl%second line\"", |_| "\n");
    t.expression(&["trimmed %texts%"], TEXT, Many::As(0), "Without spaces at the start and end.", "set {_x} to trimmed {_x}", |c| each(c, 0, |t| t.trim().to_owned()));
    t.expression(&["reversed text %text%"], TEXT, Many::One, "A text from the last to the first letter.", "send reversed text \"abc\"", |c| c.text(0).map(|t| t.chars().rev().collect::<String>()));
    t.expression(
        &["[a] random [an:alphanumeric] (character|letter) (from|between) %text% (to|and) %text%", "%number% random [an:alphanumeric] (character|letter)s (from|between) %text% (to|and) %text%"],
        TEXT,
        Many::Many,
        "Letters by chance.",
        "send \"%join 5 random characters between \"a\" and \"z\"%\"",
        |c| {
            let (n, at) = if c.pattern() == 1 { (c.int(0).unwrap_or(0).clamp(0, 10_000), 1) } else { (1, 0) };
            let end = |s: Option<Rc<str>>| s.and_then(|s| s.chars().next()).map(|c| c as u32);
            let (Some(a), Some(b)) = (end(c.text(at)), end(c.text(at + 1))) else { return vec![] };
            let an = c.tag("an");
            let all: Vec<char> = (a.min(b)..=a.max(b)).filter_map(char::from_u32).filter(|c| !an || c.is_ascii_alphanumeric()).collect();
            if all.is_empty() {
                return vec![];
            }
            (0..n).map(|_| all[crate::host::random(0, all.len() as i64 - 1) as usize].to_string()).collect()
        },
    )
    .many = Many::Unknown;
    t.expression(&["[the] code([ ]point| position) of %text%", "%text%'[s] code([ ]point| position)"], NUM, Many::One, "The number of the first letter in Unicode.", "send \"%codepoint of \"A\"%\"", |c| c.text(0)?.chars().next().map(|c| c as u32 as f64));
    t.expression(&["character (from|at|with) code([ ]point| position) %number%"], TEXT, Many::One, "The letter with a number in Unicode.", "send character from codepoint 65", |c| char::from_u32(c.num(0)? as u32).map(String::from));
    t.expression(&["[the] hex[adecimal] code of %colors%", "%colors%'[s] hex[adecimal] code"], TEXT, Many::As(0), "A colour as six letters and digits.", "send \"<#%hex code of rgb(100, 10, 10)%>dark red\"", |c| {
        c.vals(0).iter().filter_map(|v| if let Value::Color(rgb) = v { Some(format!("{rgb:06X}")) } else { None }).collect::<Vec<_>>()
    });
    t.expression(&["[the] colo[u]r[s] (from|of) hex[adecimal] code[s] %texts%"], COLOR, Many::As(0), "A colour from its code, with or without #.", "set {_c} to color from hex code \"#FFBBA7\"", |c| {
        // eight digits begin with how solid it is
        let rgb = |t: &Rc<str>| u32::from_str_radix(t.trim_start_matches('#'), 16).ok().map(|n| Value::Color(n & 0xff_ffff));
        c.texts(0).iter().filter_map(rgb).collect::<Vec<_>>()
    });
    t.expression(&["%colors%'[s] (red:red|green:green|blue) (value|component)", "[the] (red:red|green:green|blue) (value|component) of %colors%"], NUM, Many::As(0), "How much of a colour is in another, from 0 to 255.", "send \"%red value of rgb(100, 0, 50)%\"", |c| {
        let shift = if c.tag("red") { 16 } else if c.tag("green") { 8 } else { 0 };
        c.vals(0).iter().filter_map(|v| if let Value::Color(rgb) = v { Some((rgb >> shift & 0xff) as f64) } else { None }).collect::<Vec<_>>()
    });

    t.expression(&["[a] random uuid"], TEXT, Many::One, "A new unique id.", "set {_id} to random uuid", |_| {
        let r = || crate::host::random(0, u32::MAX as i64) as u64;
        crate::value::uuid_text(&format!("{:08x}{:04x}4{:03x}a{:03x}{:08x}{:04x}", r(), r() & 0xffff, r() & 0xfff, r() & 0xfff, r(), r() & 0xffff))
    });
    t.expression(
        &["%texts% parsed as [a[n]] (number:(number|integer|int|num)|player:player|item:(item|itemtype|item type|block)|timespan:(timespan|time span)|location:location|boolean:boolean|color:colo[u]r|entity type:entity[ ]type|gamemode:game[ ]mode|world:world)"],
        ANY,
        Many::As(0),
        "Understands a text as something else. Not set if that is not possible.",
        "set {_n} to arg-1 parsed as number",
        |c| {
            let tag = c.call.tags.first().copied().unwrap_or("number");
            let ty = by_name(tag).map_or(NUM, |t| t.0);
            c.texts(0)
                .iter()
                .filter_map(|t| match ty {
                    PLAYER => crate::server::find_player(t).map(Value::from),
                    WORLD => crate::value::world(t).map(Value::from),
                    ty => literals(t, ty).into_iter().next(),
                })
                .collect::<Vec<_>>()
        },
    );
    t.expression(&["[the] colo[u]r code of %colors%"], TEXT, Many::As(0), "What gives text this colour.", "send \"%color code of {_color}%Hello\"", |c| c.vals(0).iter().filter_map(|v| if let Value::Color(c) = v { Some(color_code(*c)) } else { None }).collect::<Vec<_>>());
    t.expression(&["[the] %*color% colo[u]r"], COLOR, Many::One, "A colour.", "set {_c} to red color", |c| c.one(0));
    t.check(&["%texts% (start[s] with|not:(doesn't|does not|don't) start with) %texts%"], "How does a text start?", "if message starts with \"!\":\n    cancel event", |v, c| {
        let (t, any) = (v.show().to_lowercase(), c.is_or(1));
        let w = c.texts(1);
        let has = |w: &Rc<str>| t.starts_with(&w.to_lowercase());
        if any { w.iter().any(has) } else { !w.is_empty() && w.iter().all(has) }
    });
    t.check(&["%texts% (end[s] with|not:(doesn't|does not|don't) end with) %texts%"], "How does a text end?", "if message ends with \"?\":\n    send \"Good question\"", |v, c| {
        let (t, any) = (v.show().to_lowercase(), c.is_or(1));
        let w = c.texts(1);
        let has = |w: &Rc<str>| t.ends_with(&w.to_lowercase());
        if any { w.iter().any(has) } else { !w.is_empty() && w.iter().all(has) }
    });
    t.check(&["%texts% [part:partially] (match[es]|not:(doesn't|does not|don't) match) %texts%"], "Does a text fit a regular expression?", "if arg-1 matches \"[a-z]+\":\n    send \"Only letters\"", |v, c| {
        let part = c.tag("part");
        let t = v.show();
        c.texts(1).iter().any(|r| regex(&if part { r.to_string() } else { format!("^(?:{r})$") }).is_some_and(|r| r.is_match(&t)))
    });
    t.check(&["%texts% {is} alphanumeric"], "Only letters and digits?", "if arg-1 is alphanumeric:\n    send \"Fine\"", |v, _| {
        let t = v.show();
        !t.is_empty() && t.chars().all(char::is_alphanumeric)
    });
}
