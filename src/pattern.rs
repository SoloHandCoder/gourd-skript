//! The little language in which the tables describe syntax.
//!
//! - `[x]` can be left out, `(a|b)` is a choice, `%number%` is an expression of that type, `%-number%` one that has no
//!   replacement when it is missing, `%*number%` only takes something written out. `%numbers%` may be several.
//! - `:word` and `tag:(...)` leave a tag that the code can ask for, `<.+>` takes any text.
//! - `{is}`, `{has}`, `{can}`, `{does}`, `{was}` and `{will}` stand for all their forms, with the tag `not` for negative ones.
use crate::types::{self, Ty};
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq)]
pub enum El {
    Lit(String),
    Slot(Slot),
    /// Anything, for things that are parsed in another way.
    Text,
    Choice(Vec<Vec<El>>),
    Tag(&'static str),
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    pub ty: Ty,
    pub plural: bool,
    /// Has no replacement when it is missing.
    pub optional: bool,
    pub literal: bool,
    /// Its place among all slots of the pattern.
    pub index: usize,
}
#[derive(Debug)]
pub struct Pattern {
    pub source: &'static str,
    pub els: Vec<El>,
    pub slots: Vec<Slot>,
    /// A match has at least one of these words. `None` if nothing is certain.
    pub words: Option<Vec<String>>,
}

const FORMS: [(&str, &str); 6] = [
    ("{is}", "(is|are|not:(isn't|is not|isnt|aren't|are not|arent))"),
    ("{has}", "(has|have|not:(doesn't have|does not have|don't have|do not have|has not|have not|hasn't|haven't))"),
    ("{can}", "(can|not:(can't|cannot|can not))"),
    ("{does}", "[not:(doesn't|does not|don't|do not)]"),
    ("{was}", "(was|were|not:(wasn't|was not|weren't|were not))"),
    ("{will}", "(will|not:(won't|will not))"),
];

impl Pattern {
    /// Panics if the pattern is wrong; a test compiles all of them.
    pub fn new(source: &'static str) -> Self {
        let mut text = source.to_owned();
        for (short, long) in FORMS {
            text = text.replace(short, long);
        }
        let mut p = Parser { rest: &text, slots: vec![], source };
        let els = p.sequence();
        assert!(p.rest.is_empty(), "unbalanced brackets in the pattern {source:?}");
        let slots = p.slots;
        let words = needed(&els);
        Self { source, els, slots, words }
    }
}

struct Parser<'a> {
    rest: &'a str,
    slots: Vec<Slot>,
    source: &'static str,
}
impl Parser<'_> {
    fn next(&mut self) -> Option<char> {
        let c = self.rest.chars().next()?;
        self.rest = &self.rest[c.len_utf8()..];
        Some(c)
    }
    fn sequence(&mut self) -> Vec<El> {
        let mut out = vec![];
        let mut lit = String::new();
        while let Some(c) = self.rest.chars().next() {
            if "|])".contains(c) {
                break;
            }
            self.next();
            let flush = |lit: &mut String, out: &mut Vec<El>| {
                if !lit.is_empty() {
                    out.push(El::Lit(std::mem::take(lit)));
                }
            };
            match c {
                '[' | '(' => {
                    flush(&mut lit, &mut out);
                    let mut all = vec![self.sequence()];
                    loop {
                        match self.next() {
                            Some('|') => all.push(self.sequence()),
                            Some(']') if c == '[' => {
                                all.push(vec![]);
                                break;
                            }
                            Some(')') if c == '(' => break,
                            _ => panic!("unbalanced brackets in the pattern {:?}", self.source),
                        }
                    }
                    out.push(El::Choice(all));
                }
                '%' => {
                    flush(&mut lit, &mut out);
                    let (name, rest) = self.rest.split_once('%').unwrap_or_else(|| panic!("a lonely % in the pattern {:?}", self.source));
                    let bare = name.trim_start_matches(['-', '*', '~']);
                    let flags = &name[..name.len() - bare.len()];
                    let (ty, plural) = types::by_names(bare).unwrap_or_else(|| panic!("unknown type {name:?} in the pattern {:?}", self.source));
                    let slot = Slot { ty, plural, optional: flags.contains('-'), literal: flags.contains('*'), index: self.slots.len() };
                    self.slots.push(slot);
                    out.push(El::Slot(slot));
                    self.rest = rest;
                }
                '<' if self.rest.starts_with(".+>") => {
                    flush(&mut lit, &mut out);
                    self.rest = &self.rest[3..];
                    out.push(El::Text);
                }
                ':' => {
                    // `tag:text` or `:word`, which is both
                    let word = lit.trim_end_matches(|c: char| c.is_ascii_alphabetic()).len();
                    let mut tag = lit.split_off(word);
                    if tag.is_empty() {
                        tag = self.rest[..self.rest.find(|c: char| !c.is_alphanumeric()).unwrap_or(self.rest.len())].to_owned();
                    }
                    flush(&mut lit, &mut out);
                    out.push(El::Tag(tag.leak()));
                }
                '\\' => lit.extend(self.next()),
                _ => lit.push(c.to_ascii_lowercase()),
            }
        }
        if !lit.is_empty() {
            out.push(El::Lit(lit));
        }
        out
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric()
}
/// Splits text the way the index does.
pub fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c| !is_word(c)).filter(|w| !w.is_empty())
}
/// Can a word at the edge of a part go on in its neighbour, as in `block[s]` or `white[ ]list`?
fn glued(els: &[El], at: usize, forward: bool) -> bool {
    let next = if forward { Some(at + 1) } else { at.checked_sub(1) };
    let edge = |l: &str| if forward { l.starts_with(is_word) } else { l.ends_with(is_word) };
    match next.and_then(|n| Some((n, els.get(n)?))) {
        None | Some((_, El::Slot(_) | El::Text)) => false,
        Some((n, El::Tag(_))) => glued(els, n, forward),
        Some((_, El::Lit(l))) => edge(l),
        Some((n, El::Choice(c))) => c.iter().any(|b| match if forward { b.first() } else { b.last() } {
            Some(El::Lit(x)) => edge(x),
            Some(_) => true,
            None => glued(els, n, forward),
        }),
    }
}
/// Words of which at least one is in every match.
fn needed(els: &[El]) -> Option<Vec<String>> {
    let mut best: Option<Vec<String>> = None;
    let mut consider = |new: Vec<String>| {
        let worth = |w: &Vec<String>| {
            let common = |w: &String| ["of", "to", "the", "is", "are", "in", "at", "from", "and", "with", "on", "a"].contains(&w.as_str());
            (w.iter().any(common), w.len(), std::cmp::Reverse(w.iter().map(String::len).min().unwrap_or(0)))
        };
        if !new.is_empty() && best.as_ref().is_none_or(|b| worth(&new) < worth(b)) {
            best = Some(new);
        }
    };
    for (i, e) in els.iter().enumerate() {
        match e {
            El::Lit(l) => {
                let list: Vec<&str> = words(l).collect();
                for (n, w) in list.iter().enumerate() {
                    let at_start = n == 0 && l.starts_with(w) && glued(els, i, false);
                    let at_end = n + 1 == list.len() && l.ends_with(w);
                    let ending = match els.get(i + 1) {
                        Some(El::Choice(c)) if at_end => Some(c),
                        _ => None,
                    };
                    if at_start {
                        continue;
                    }
                    if at_end && glued(els, i, true) {
                        // only simple endings
                        let ends: Option<Vec<String>> = ending.and_then(|c| {
                            c.iter()
                                .map(|b| match &b[..] {
                                    [] => Some(w.to_string()),
                                    [El::Lit(x)] => words(&format!("{w}{x}")).next().map(str::to_owned),
                                    _ => None,
                                })
                                .collect()
                        });
                        // `b[s]` before more text could go on even further
                        let more = matches!(els.get(i + 2), Some(El::Choice(_)))
                            || matches!(els.get(i + 2), Some(El::Lit(l)) if l.starts_with(is_word));
                        if let Some(ends) = ends.filter(|_| !more) {
                            consider(ends);
                        }
                        continue;
                    }
                    consider(vec![w.to_string()]);
                }
            }
            El::Choice(c) => {
                if glued(els, i, false) || glued(els, i, true) {
                    continue;
                }
                if let Some(all) = c.iter().map(|b| needed(b)).collect::<Option<Vec<_>>>() {
                    consider(all.concat());
                }
            }
            _ => {}
        }
    }
    best
}

/// Where a match put things.
#[derive(Debug, Default, Clone)]
pub struct Found {
    /// One for each slot of the pattern.
    pub slots: Vec<Option<(usize, usize)>>,
    pub tags: Vec<&'static str>,
    pub texts: Vec<(usize, usize)>,
    /// How many letters of the pattern itself were used.
    pub letters: usize,
}

/// Text prepared for matching.
pub struct Input {
    pub text: Rc<str>,
    lower: String,
    /// For each opening quote or bracket the place after its end.
    jumps: Vec<(usize, usize)>,
}
impl Input {
    pub fn new(text: Rc<str>) -> Self {
        let jumps = jumps(&text);
        Self { lower: text.to_ascii_lowercase(), text, jumps }
    }
    /// The end of the bracket that opens there.
    pub fn end_of(&self, at: usize) -> Option<usize> {
        self.jump(at)
    }
    fn jump(&self, at: usize) -> Option<usize> {
        self.jumps.binary_search_by_key(&at, |j| j.0).ok().map(|i| self.jumps[i].1)
    }
}
/// The end of a string that starts at `at`, which is a quote. Expressions between percent signs may have quotes, too.
pub fn string_end(s: &str, at: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = at + 1;
    let mut inside = false;
    while i < b.len() {
        match b[i] {
            b'%' => inside = !inside,
            b'{' if inside => i = variable_end(s, i)? - 1,
            b'"' if !inside => {
                if b.get(i + 1) != Some(&b'"') {
                    return Some(i + 1);
                }
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    None
}
/// The place after the `}` that belongs to the `{` at `at`.
pub fn variable_end(s: &str, at: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in s.as_bytes()[at..].iter().enumerate() {
        match c {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at + i + 1);
                }
            }
            _ => {}
        }
    }
    None
}
fn jumps(s: &str) -> Vec<(usize, usize)> {
    let b = s.as_bytes();
    let (mut out, mut open) = (vec![], vec![]);
    let mut i = 0;
    while i < b.len() {
        let end = match b[i] {
            b'"' => string_end(s, i),
            b'{' => variable_end(s, i),
            b'(' => {
                open.push(i);
                None
            }
            b')' => {
                if let Some(o) = open.pop() {
                    out.push((o, i + 1));
                }
                None
            }
            _ => None,
        };
        match end {
            Some(e) => {
                out.push((i, e));
                i = e;
            }
            None => i += 1,
        }
    }
    out.sort_unstable();
    out
}

struct Matcher<'a> {
    input: &'a Input,
    found: Found,
    steps: u32,
}
/// The ways the pattern fits the whole text, the most likely first.
pub fn matches(p: &Pattern, input: &Input) -> Vec<Found> {
    const MOST: usize = 60;
    let found = Found { slots: vec![None; p.slots.len()], ..Found::default() };
    let mut m = Matcher { input, found, steps: 0 };
    let len = input.lower.len();
    let mut out = vec![];
    m.go(&p.els, 0, &mut |m, at| {
        if at == len {
            out.push(m.found.clone());
        }
        out.len() >= MOST
    });
    out
}
type Next<'n, 'a> = &'n mut dyn FnMut(&mut Matcher<'a>, usize) -> bool;
impl<'a> Matcher<'a> {
    fn go(&mut self, els: &[El], at: usize, next: Next<'_, 'a>) -> bool {
        self.steps += 1;
        if self.steps > 20_000 {
            return false; // such a line is hopeless
        }
        let Some((first, rest)) = els.split_first() else { return next(self, at) };
        let text = &self.input.lower;
        match first {
            El::Lit(l) => {
                let Some(end) = literal(text, at, l) else { return false };
                self.found.letters += l.len();
                let ok = self.go(rest, end, next);
                self.found.letters -= l.len();
                ok
            }
            El::Tag(t) => {
                self.found.tags.push(t);
                let ok = self.go(rest, at, next);
                self.found.tags.pop();
                ok
            }
            El::Choice(all) => all.iter().any(|branch| self.go(branch, at, &mut |m, at| m.go(rest, at, next))),
            El::Slot(_) | El::Text => {
                let b = text.as_bytes();
                let mut start = at;
                while b.get(start) == Some(&b' ') {
                    start += 1;
                }
                let mut end = start;
                while end < b.len() {
                    end = self.input.jump(end).unwrap_or(end + 1);
                    while !text.is_char_boundary(end) {
                        end += 1;
                    }
                    // not in the middle of a word
                    if end < b.len() && is_word(b[end] as char) && is_word(b[end - 1] as char) && !(b[end - 1].is_ascii_digit() && b[end].is_ascii_alphabetic()) || b[end - 1] == b' ' {
                        continue;
                    }
                    let old = match first {
                        El::Slot(s) => std::mem::replace(&mut self.found.slots[s.index], Some((start, end))),
                        _ => {
                            self.found.texts.push((start, end));
                            None
                        }
                    };
                    if self.go(rest, end, next) {
                        return true;
                    }
                    match first {
                        El::Slot(s) => self.found.slots[s.index] = old,
                        _ => drop(self.found.texts.pop()),
                    }
                }
                false
            }
        }
    }
}
/// Matches a fixed part. A space in the pattern may be used up already, because the words around it are optional.
fn literal(text: &str, mut at: usize, lit: &str) -> Option<usize> {
    let b = text.as_bytes();
    for c in lit.bytes() {
        if c == b' ' {
            if b.get(at) == Some(&b' ') {
                at += 1;
            } else if at != 0 && at != b.len() && b[at - 1] != b' ' {
                return None;
            }
        } else if b.get(at) == Some(&c) {
            at += 1;
        } else {
            return None;
        }
    }
    Some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn try_match(p: &'static str, text: &str) -> Option<(Vec<Option<String>>, Vec<&'static str>)> {
        let input = Input::new(text.into());
        let f = matches(&Pattern::new(p), &input).into_iter().next()?;
        Some((f.slots.iter().map(|s| s.map(|(a, b)| text[a..b].to_owned())).collect(), f.tags))
    }
    fn slots(p: &'static str, text: &str) -> Vec<String> {
        try_match(p, text).unwrap_or_else(|| panic!("{p} / {text}")).0.into_iter().map(|s| s.unwrap_or("-".into())).collect()
    }

    #[test]
    fn matching() {
        assert_eq!(slots("send [the] message[s] %objects% [to %players%]", "Send the message \"to me\" to {_p::%to x%}"), ["\"to me\"", "{_p::%to x%}"]);
        assert_eq!(slots("send [the] message[s] %objects% [to %players%]", "send messages {x}"), ["{x}", "-"]);
        assert_eq!(slots("(message|send [message]) %objects%", "send 5"), ["5"]);
        assert_eq!(slots("%object% is %object%", "f(a is b) is \"c is d\""), ["f(a is b)", "\"c is d\""]);
        assert_eq!(slots("[the] health of %entities%", "health of the player"), ["the player"]);
        assert!(try_match("health of %entities%", "healthof x").is_none());
        assert!(try_match("kill %entities%", "killer x").is_none());
        assert!(try_match("block[s]", "block x").is_none());
        assert_eq!(slots("say \"\\[\" %object%", "say \"[\" x"), ["x"]);
    }
    #[test]
    fn tags() {
        let t = |p, s| try_match(p, s).unwrap().1;
        assert_eq!(t("%players% {is} online", "bob isn't online"), ["not"]);
        assert_eq!(t("[:un]ban %players%", "unban x"), ["un"]);
        assert_eq!(t("(up:(higher|above)|down:below) %object%", "above x"), ["up"]);
        assert!(t("%players% {is} online", "bob is online").is_empty());
    }
    #[test]
    fn needed_words() {
        let n = |p| Pattern::new(p).words;
        assert_eq!(n("[the] health of %entities%").unwrap(), ["health"]);
        assert_eq!(n("block[s] of %objects%").unwrap(), ["blocks", "block"]);
        assert_eq!(n("(kill|slay) %entities%").unwrap(), ["kill", "slay"]);
        assert_eq!(n("%object%[ ]x[ ]%object%"), None.or(Pattern::new("%object%[ ]x[ ]%object%").words));
        assert_eq!(n("[%number%]"), None);
        assert_eq!(n("%texts% white[ ]list"), None);
        assert_eq!(n("set game[ ]mode").unwrap(), ["set"]);
    }
    #[test]
    fn strings_and_brackets() {
        let s = r#""a ""b"" %"x"% {" rest"#;
        assert_eq!(&s[..string_end(s, 0).unwrap()], r#""a ""b"" %"x"% {""#);
        assert_eq!(variable_end("{a::%{b}%} x", 0), Some(10));
        assert_eq!(string_end("\"open", 0), None);
    }
}
