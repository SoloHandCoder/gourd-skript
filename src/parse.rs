//! Understands lines of scripts with the help of the table.
use crate::names;
use crate::pattern::{Found, Input, Slot, matches, string_end, variable_end};
use crate::run::{Call, Cond, Expr, Looped, Op, Part, Var};
use crate::script::Signature;
use crate::syntax::{Effect, EventDef, Many, Mode, Row, Section, Table};
use crate::text;
use crate::types::{self, ANY, Ty};
use crate::value::{Value, literals};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// A line with the lines that belong to it.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub line: u32,
    /// Without the colon if it has one.
    pub text: String,
    /// It ended with a colon.
    pub section: bool,
    pub children: Vec<Node>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub line: u32,
    pub text: String,
    pub hint: Option<String>,
    /// The script still works.
    pub warning: bool,
}

/// Cuts off the comment.
fn without_comment(l: &str) -> String {
    let mut out = String::new();
    let b = l.as_bytes();
    let (mut i, mut start) = (0, 0);
    while i < b.len() {
        match b[i] {
            b'"' => {
                if let Some(e) = string_end(l, i) {
                    i = e;
                    continue;
                }
            }
            b'#' if b.get(i + 1) == Some(&b'#') => {
                out += &l[start..=i];
                i += 2;
                start = i;
                continue;
            }
            // a colour as in `<#ff0000>` isn't a comment, also outside of quotes
            b'#' if i > 0 && b"<&{".contains(&b[i - 1]) => {}
            b'#' => {
                out += &l[start..i];
                return out;
            }
            _ => {}
        }
        i += 1;
    }
    out + &l[start..]
}

/// Cuts a file into lines that belong to each other by their indentation.
pub fn nodes(source: &str, problems: &mut Vec<Problem>) -> Vec<Node> {
    struct Line {
        width: usize,
        node: Node,
    }
    let mut lines = vec![];
    let mut comment = false;
    for (n, raw) in source.trim_start_matches('\u{FEFF}').lines().enumerate() {
        if raw.trim() == "###" {
            comment = !comment;
            continue;
        }
        if comment {
            continue;
        }
        let l = without_comment(raw);
        let text = l.trim();
        if text.is_empty() {
            continue;
        }
        let width = l.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum();
        let section = text.ends_with(':');
        let text = text.strip_suffix(':').unwrap_or(text).trim_end().to_owned();
        lines.push(Line { width, node: Node { line: n as u32 + 1, text, section, children: vec![] } });
    }
    // open sections, the outermost first
    let mut open: Vec<Line> = vec![];
    let mut out = vec![];
    fn close(open: &mut Vec<Line>, out: &mut Vec<Node>) {
        if let Some(l) = open.pop() {
            match open.last_mut() {
                Some(p) => p.node.children.push(l.node),
                None => out.push(l.node),
            }
        }
    }
    let mut widths: Vec<usize> = vec![];
    for mut l in lines {
        while open.last().is_some_and(|o| o.width >= l.width) {
            close(&mut open, &mut out);
            widths.truncate(open.len() + 1);
        }
        let problem = |text: &str, hint: &str| Problem { line: l.node.line, text: text.into(), hint: Some(hint.into()), warning: false };
        if let Some(p) = open.last() {
            if !p.node.section {
                problems.push(problem(
                    "this line is further to the right than the one above, but that doesn't end with a colon",
                    "remove the spaces at the start, or put a : at the end of the line above",
                ));
                l.width = p.width;
                close(&mut open, &mut out);
            }
        }
        let level = open.len();
        match widths.get(level) {
            Some(w) if *w != l.width => problems.push(problem(
                "the spaces or tabs at the start of this line don't fit the lines around it",
                "all lines that belong together start with the same number of spaces or tabs",
            )),
            Some(_) => {}
            None => widths.push(l.width),
        }
        if open.len() >= 40 {
            problems.push(problem("there are too many sections in each other", "use functions"));
            break;
        }
        open.push(l);
    }
    while !open.is_empty() {
        close(&mut open, &mut out);
    }
    out
}

/// Puts the values of options where `{@name}` stands.
pub fn put_options(text: &str, options: &HashMap<String, String>) -> Result<String, String> {
    let mut out = text.to_owned();
    // options can contain options
    for _ in 0..10 {
        let Some(at) = out.find("{@") else { return Ok(out) };
        let Some(end) = out[at..].find('}') else { return Ok(out) };
        let name = out[at + 2..at + end].trim().to_lowercase();
        let Some(v) = options.get(&name) else { return Err(name) };
        out = format!("{}{v}{}", &out[..at], &out[at + end + 1..]);
        if out.len() > 100_000 {
            break;
        }
        // the same option often stands more than once
        while let Some(at) = out.find(&format!("{{@{name}}}")).filter(|_| !v.contains("{@") && out.len() < 100_000) {
            out.replace_range(at..at + name.len() + 3, v);
        }
    }
    let mut left = out.as_str();
    while let Some((_, r)) = left.split_once("{@") {
        let Some((n, r)) = r.split_once('}') else { break };
        if !options.contains_key(&n.trim().to_lowercase()) {
            return Err(n.trim().into());
        }
        left = r;
    }
    if out.contains("{@") && out.len() < 100_000 { put_options(&out, options) } else { Ok(out) }
}

/// Parts of text in turns: outside and inside of percent signs.
fn percent_parts(s: &str, quotes: bool) -> Result<Vec<(bool, String)>, String> {
    let b = s.as_bytes();
    let mut out = vec![(false, String::new())];
    let (mut i, mut start) = (0, 0);
    while i < b.len() {
        if b[i] == b'"' && b.get(i + 1) == Some(&b'"') && quotes {
            out.last_mut().unwrap().1 += &s[start..=i];
            i += 2;
            start = i;
            continue;
        }
        if b[i] != b'%' {
            i += 1;
            continue;
        }
        out.last_mut().unwrap().1 += &s[start..i];
        if b.get(i + 1) == Some(&b'%') {
            out.last_mut().unwrap().1.push('%');
            i += 2;
            start = i;
            continue;
        }
        // the end of the expression
        let mut e = i + 1;
        let end = loop {
            match b.get(e) {
                None => return Err("a % is alone in this text; write %% if you want a percent sign".into()),
                Some(b'%') => break e,
                Some(b'"') => e = string_end(s, e).ok_or("a quote is missing inside of %...%")?,
                Some(b'{') => e = variable_end(s, e).ok_or("a } is missing")?,
                Some(_) => e += 1,
            }
        };
        out.push((true, s[i + 1..end].to_owned()));
        out.push((false, String::new()));
        i = end + 1;
        start = i;
    }
    out.last_mut().unwrap().1 += &s[start..];
    Ok(out)
}

pub struct LoopInfo {
    ty: Ty,
    /// Unknown types come from variables.
    from_variable: bool,
    /// The words that were looped, for `loop-player`.
    words: String,
}
/// A section while it is parsed, for `exit` and `continue`.
struct Scope {
    is_loop: bool,
    /// It has a place in the list of running loops.
    runs: bool,
    exits: Vec<usize>,
    continues: Vec<usize>,
}
pub struct ArgInfo {
    pub ty: Ty,
    pub many: bool,
}

pub struct Parser<'a> {
    table: &'static Table,
    /// Finds functions of all scripts by name.
    functions: &'a dyn Fn(&str) -> Option<Rc<Signature>>,
    pub event: Option<&'static EventDef>,
    pub args: Vec<ArgInfo>,
    /// Inside a function: what it returns, if anything.
    pub returns: Option<Option<(Ty, bool)>>,
    loops: Vec<LoopInfo>,
    scopes: Vec<Scope>,
    waited: bool,
    /// Things made by the sections around: their type and the variable that has them.
    made: Vec<(Ty, Rc<Expr>)>,
    input: Vec<Ty>,
    pub line: u32,
    memo: HashMap<(String, Ty), Option<Rc<Expr>>>,
    budget: u32,
    depth: u32,
    best: Option<(usize, String)>,
    quiet: u32,
    /// This line is a loop, so `arrows` are all arrows.
    looping: bool,
    pub problems: Vec<Problem>,
}

pub fn ty_of(e: &Expr) -> Ty {
    match e {
        Expr::Lit(v) => v.iter().fold(Ty(0), |t, v| t | v.ty()),
        Expr::List(all, _) => all.iter().fold(Ty(0), |t, e| t | ty_of(e)),
        Expr::Text(_) => types::TEXT,
        Expr::Var(_) => ANY,
        Expr::Call(def, call) => match def.like.and_then(|l| call.args.get(l)?.as_ref()) {
            Some(e) => ty_of(e),
            None => def.ty,
        },
        Expr::Event(_, t, _) | Expr::Loop(_, _, t) | Expr::Arg(_, t, _) | Expr::Args(t) | Expr::Function(_, _, t, _) | Expr::As(_, t, _) => *t,
        Expr::BuiltIn(d, _) => d.ty,
        Expr::Math(op, a, b) => math_ty(*op, ty_of(a), ty_of(b)).unwrap_or(ANY),
        Expr::Choose(_, a, b) | Expr::Else(a, b) => ty_of(a) | ty_of(b),
        Expr::Test(_) => types::BOOL,
        Expr::Where(e, _) => ty_of(e),
        Expr::Map(_, e) => ty_of(e),
        Expr::InputIndex => types::TEXT,
        Expr::Input | Expr::Last(_) | Expr::Reduced | Expr::Reduce(..) => ANY,
    }
}
pub fn is_many(e: &Expr) -> bool {
    match e {
        Expr::List(_, or) => !or,
        Expr::Var(v) => v.list,
        Expr::Call(def, call) => match def.many {
            Many::One => false,
            Many::Unknown => true,
            Many::Many => true,
            Many::As(n) => call.args.get(n).is_some_and(|a| a.as_ref().is_some_and(|a| is_many(a))),
        },
        Expr::Event(_, _, m) | Expr::Arg(_, _, m) | Expr::Function(_, _, _, m) | Expr::As(_, _, m) => *m,
        Expr::Args(_) | Expr::Where(..) | Expr::Map(..) => true,
        Expr::BuiltIn(d, _) => d.many,
        Expr::Choose(_, a, b) | Expr::Else(a, b) => is_many(a) || is_many(b),
        _ => false,
    }
}
/// What calculating with two types gives.
fn math_ty(op: char, a: Ty, b: Ty) -> Option<Ty> {
    use types::*;
    let one = |a: Ty, b: Ty| {
        Some(match (op, a, b) {
            (_, NUM, NUM) => NUM,
            ('+', TEXT, _) | ('+', _, TEXT) => TEXT,
            ('+' | '-', SPAN, SPAN) => SPAN,
            ('/', SPAN, SPAN) => NUM,
            ('*' | '/', SPAN, NUM) | ('*', NUM, SPAN) => SPAN,
            ('+' | '-', DATE, SPAN) => DATE,
            ('-', DATE, DATE) => SPAN,
            ('+' | '-', TIME, SPAN) => TIME,
            ('+' | '-' | '*' | '/', VECTOR, VECTOR) | ('*' | '/', VECTOR, NUM) | ('*', NUM, VECTOR) => VECTOR,
            ('+' | '-', LOC | BLOCK | PLAYER | ENTITY, VECTOR) => LOC,
            ('-', LOC, LOC) => VECTOR,
            _ => return None,
        })
    };
    match (a == ANY, b == ANY) {
        (true, true) => return Some(ANY),
        // `{x} + 1`
        (true, false) if b == NUM => return Some(if op == '*' || op == '/' { NUM | SPAN | VECTOR } else { NUM }),
        (false, true) if a == NUM => return Some(if op == '*' { NUM | SPAN | VECTOR } else { NUM }),
        (true, false) if b == TEXT && op == '+' => return Some(TEXT),
        (false, true) if a == TEXT && op == '+' => return Some(TEXT),
        (true, false) if (b == SPAN || b == VECTOR) => return Some(ANY),
        (false, true) if a.has(SPAN | DATE | VECTOR | LOC | TIME) => return Some(ANY),
        (true, false) | (false, true) => return None,
        _ => {}
    }
    let bits = |t: Ty| (0..40).map(|b| Ty(1 << b)).filter(move |x| t.has(*x));
    let all = bits(a).flat_map(|x| bits(b).filter_map(move |y| one(x, y))).fold(Ty(0), |a, b| a | b);
    (all != Ty(0)).then_some(all)
}

/// Finds the places outside of quotes and brackets where one of the words stands.
fn outside(s: &str, words: &[&'static str]) -> Vec<(usize, &'static str)> {
    let low = s.to_ascii_lowercase();
    let b = low.as_bytes();
    let mut out = vec![];
    let (mut i, mut depth) = (0, 0);
    while i < b.len() {
        match b[i] {
            b'"' => {
                i = string_end(s, i).unwrap_or(b.len());
                continue;
            }
            b'{' => {
                i = variable_end(s, i).unwrap_or(b.len());
                continue;
            }
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            if let Some(w) = words.iter().find(|w| b[i..].starts_with(w.as_bytes())) {
                out.push((i, *w));
            }
        }
        i += 1;
    }
    out
}

fn is_name(s: &str) -> bool {
    s.starts_with(|c: char| c.is_alphabetic() || c == '_') && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}
fn ordinal(s: &str) -> Option<usize> {
    const NAMES: [&str; 5] = ["first", "second", "third", "fourth", "fifth"];
    NAMES.iter().position(|n| *n == s).map(|n| n + 1).or_else(|| {
        let digits = s.strip_suffix("st").or(s.strip_suffix("nd")).or(s.strip_suffix("rd")).or(s.strip_suffix("th"))?;
        digits.parse().ok()
    })
}
fn short(s: &str) -> String {
    if s.chars().count() > 80 { format!("{}...", s.chars().take(77).collect::<String>()) } else { s.into() }
}
fn an(what: &str) -> String {
    format!("{} {what}", if what.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" })
}

impl<'a> Parser<'a> {
    pub fn new(functions: &'a dyn Fn(&str) -> Option<Rc<Signature>>) -> Self {
        Self {
            table: Table::all(),
            functions,
            event: None,
            args: vec![],
            returns: None,
            loops: vec![],
            scopes: vec![],
            waited: false,
            made: vec![],
            input: vec![],
            line: 0,
            memo: HashMap::new(),
            budget: 0,
            depth: 0,
            best: None,
            quiet: 0,
            looping: false,
            problems: vec![],
        }
    }
    /// Starts with something new.
    pub fn start(&mut self, line: u32) {
        self.line = line;
        self.memo.clear();
        self.best = None;
        self.budget = 6000;
    }
    pub fn problem(&mut self, text: impl Into<String>, hint: Option<String>) {
        self.problems.push(Problem { line: self.line, text: text.into(), hint, warning: false });
    }
    pub fn warn(&mut self, text: impl Into<String>) {
        self.problems.push(Problem { line: self.line, text: text.into(), hint: None, warning: true });
    }
    /// Remembers what was wrong with the part that fit best.
    fn wrong(&mut self, score: usize, text: impl FnOnce() -> String) {
        if self.quiet == 0 && self.best.as_ref().is_none_or(|b| score > b.0) {
            self.best = Some((score, text()));
        }
    }
    /// Says that the line wasn't understood, and why.
    fn not_understood(&mut self, what: &str, line: &str) {
        let why = self.best.take().map(|b| b.1);
        let hint = self.hint(line);
        match why {
            Some(w) => self.problem(w, hint),
            None => self.problem(format!("I don't understand this {what}: {}", short(line)), hint),
        }
    }

    // ---- rows ----

    /// Tries one pattern of a row.
    fn row(&mut self, row: &'static Row, pattern: usize, input: &Input) -> Option<Call> {
        let p = &row.patterns[pattern];
        for f in matches(p, input) {
            if let Some(args) = self.slots(&p.slots, &f, input) {
                let texts = f.texts.iter().map(|(a, b)| input.text[*a..*b].into()).collect();
                return Some(Call { args, tags: f.tags, texts, pattern });
            }
        }
        None
    }
    fn slots(&mut self, slots: &[Slot], f: &Found, input: &Input) -> Option<Vec<Option<Rc<Expr>>>> {
        let mut out = Vec::with_capacity(slots.len());
        for (s, at) in slots.iter().zip(&f.slots) {
            out.push(match at {
                Some((a, b)) => {
                    let t = &input.text[*a..*b];
                    let e = if s.literal {
                        Some(literals(t, s.ty)).filter(|v| !v.is_empty()).map(|v| Rc::new(Expr::Lit(v)))
                    } else {
                        self.expr(t, s.ty)
                    };
                    let Some(e) = e else {
                        self.wrong(f.letters, || self_message(t, s.ty));
                        return None;
                    };
                    if !s.plural && is_many(&e) {
                        self.wrong(f.letters + 1, || format!("\"{}\" can be several values, but only one {} fits here", short(t), s.ty));
                        return None;
                    }
                    Some(e)
                }
                None if s.optional => None,
                None => match self.default_for(s.ty) {
                    Some(e) => Some(e),
                    None => {
                        self.wrong(f.letters, || format!("this needs {}, but there is none here; say which one, for example with \"of ...\"", an(&s.ty.to_string())));
                        return None;
                    }
                },
            });
        }
        Some(out)
    }
    /// What is meant if nothing is said: the player of the event and so on.
    fn default_for(&self, ty: Ty) -> Option<Rc<Expr>> {
        if let Some((_, e)) = self.made.iter().rev().find(|m| m.0.fits(ty)) {
            return Some(e.clone());
        }
        let event = self.event?;
        let exact = event.knows.iter().find(|k| k.ty.has(ty) && (!k.many));
        let k = exact.or_else(|| event.knows.iter().find(|k| k.ty.fits(ty) && !k.many))?;
        // the world is asked from anything that is somewhere
        Some(Rc::new(Expr::Event(k.names[0], k.ty, k.many)))
    }

    // ---- expressions ----

    /// Understands something that gives a value of a type.
    pub fn expr(&mut self, s: &str, want: Ty) -> Option<Rc<Expr>> {
        let s = s.trim();
        if s.is_empty() || self.budget == 0 || self.depth > 24 {
            return None;
        }
        let key = (s.to_owned(), want);
        if let Some(e) = self.memo.get(&key) {
            return e.clone();
        }
        self.budget -= 1;
        self.depth += 1;
        let e = self.new_expr(s, want).filter(|e| ty_of(e).fits(want));
        self.depth -= 1;
        self.memo.insert(key, e.clone());
        e
    }
    fn new_expr(&mut self, s: &str, want: Ty) -> Option<Rc<Expr>> {
        let b = s.as_bytes();
        if b[0] == b'(' {
            let input = Input::new(s.into());
            if input.end_of(0) == Some(s.len()) {
                return self.expr(&s[1..s.len() - 1], want);
            }
        }
        if b[0] == b'"' && string_end(s, 0) == Some(s.len()) {
            // "world" is the world of that name where only a world fits
            let world = want.has(types::WORLD) && !want.has(types::TEXT);
            if !types::TEXT.fits(want) && !world {
                return None;
            }
            let parts = self.text(&s[1..s.len() - 1])?;
            if world {
                let def = self.table.expressions.iter().find(|e| e.ty == types::WORLD && e.row.patterns[0].slots.first().is_some_and(|s| s.ty == types::TEXT))?;
                return Some(Rc::new(Expr::Call(def, Call { args: vec![Some(Rc::new(Expr::Text(parts)))], ..Call::default() })));
            }
            return Some(Rc::new(Expr::Text(parts)));
        }
        if b[0] == b'{' && variable_end(s, 0) == Some(s.len()) {
            return self.variable(&s[1..s.len() - 1]).map(|v| Rc::new(Expr::Var(v)));
        }
        // `7:00` is a time rather than seven minutes
        let span = if s.contains(':') && want.has(types::TIME) { types::TIME } else { types::SPAN };
        let simple = literals(s, want & (types::NUM | types::BOOL | span));
        if !simple.is_empty() {
            return Some(Rc::new(Expr::Lit(simple)));
        }
        if let Some(e) = self.special(s, want) {
            return Some(e);
        }
        // `name of player's tool ? "nothing"` is about the name, not about the tool
        if s.contains(" ? ") {
            if let Some(e) = self.choice(s, want) {
                return Some(e);
            }
        }
        // "zombie" is the kind and not all zombies, where both fit
        if want != ANY && want.has(types::KIND) && want.has(types::ENTITY) {
            let kinds = literals(s, types::KIND);
            if !kinds.is_empty() {
                return Some(Rc::new(Expr::Lit(kinds)));
            }
        }
        let input = Input::new(s.into());
        let low = s.to_lowercase();
        // `give player arrow`: an item, and not all arrows in the world
        if want.has(types::ITEM) && want.has(types::ENTITY) && names::entity(&low).is_some() && !(self.looping && low.ends_with('s')) {
            let words = literals(s, want);
            if matches!(words.first(), Some(Value::Item(_))) {
                return Some(Rc::new(Expr::Lit(words)));
            }
        }
        for (row, pattern) in self.table.find_expressions(&low) {
            let def = &self.table.expressions[row];
            if !(def.like.is_some() || def.ty.fits(want)) {
                continue;
            }
            if let Some(call) = self.row(&def.row, pattern, &input) {
                let e = Expr::Call(def, call);
                if ty_of(&e).fits(want) {
                    return Some(Rc::new(e));
                }
            }
        }
        if let Some(e) = self.choice(s, want).or_else(|| self.math(s, want)).or_else(|| self.list(s, want)) {
            return Some(e);
        }
        let words = literals(s, want);
        (!words.is_empty()).then(|| Rc::new(Expr::Lit(words)))
    }
    /// `a if c else b` and `a ? b`.
    fn choice(&mut self, s: &str, want: Ty) -> Option<Rc<Expr>> {
        for (at, w) in outside(s, &[" if ", " ? ", " otherwise "]) {
            if w != " if " {
                if let (Some(a), Some(b)) = (self.expr(&s[..at], want), self.expr(&s[at + w.len()..], want)) {
                    return Some(Rc::new(Expr::Else(a, b)));
                }
                continue;
            }
            let rest = &s[at + 4..];
            for (e, w) in outside(rest, &[" else ", " otherwise ", ", otherwise ", ", else "]) {
                let (Some(a), Some(b)) = (self.expr(&s[..at], want), self.expr(&rest[e + w.len()..], want)) else { continue };
                if let Some(c) = self.cond(&rest[..e]) {
                    return Some(Rc::new(Expr::Choose(Box::new(c), a, b)));
                }
            }
        }
        None
    }
    fn math(&mut self, s: &str, want: Ty) -> Option<Rc<Expr>> {
        use types::*;
        const OPERANDS: Ty = Ty(NUM.0 | SPAN.0 | DATE.0 | TIME.0 | VECTOR.0 | TEXT.0 | LOC.0);
        let b = s.as_bytes();
        for group in [&["+", "-"][..], &["*", "/"], &["^"]] {
            for (at, op) in outside(s, group).into_iter().rev() {
                let (before, after) = (b[..at].last().copied().unwrap_or(0), b.get(at + 1).copied().unwrap_or(0));
                let spaced = before == b' ' && after == b' ';
                // `5+3` and `{a}*2`, but not `loop-value` or `-5`
                let end = |c: u8| c.is_ascii_digit() || c == b'}' || c == b')';
                let begin = |c: u8| c.is_ascii_digit() || c == b'{' || c == b'(';
                if !(spaced || end(before) && (begin(after) || after == b' ') || before == b' ' && (after == b'{' || after == b'(') && op != "-") {
                    continue;
                }
                let (l, r) = (s[..at].trim(), s[at + 1..].trim());
                if l.is_empty() || r.is_empty() || l.ends_with(['+', '-', '*', '/', '^']) {
                    continue;
                }
                let Some(x) = self.expr(l, OPERANDS) else { continue };
                let Some(y) = self.expr(r, OPERANDS) else { continue };
                let op = op.chars().next()?;
                let Some(ty) = math_ty(op, ty_of(&x), ty_of(&y)) else { continue };
                if ty.fits(want) && !is_many(&x) && !is_many(&y) {
                    return Some(Rc::new(Expr::Math(op, x, y)));
                }
            }
        }
        None
    }
    fn list(&mut self, s: &str, want: Ty) -> Option<Rc<Expr>> {
        for (at, w) in outside(s, &[", and ", ", or ", ", nor ", " and ", " or ", " nor ", ", ", ","]) {
            let Some(first) = self.expr(&s[..at], want) else { continue };
            let Some(rest) = self.expr(&s[at + w.len()..], want) else { continue };
            let or = w.contains("or ");
            let mut all = vec![first];
            // the last word decides for all commas
            let or = match &*rest {
                Expr::List(more, o) if w == ", " || w == "," || *o == or => {
                    all.extend(more.iter().cloned());
                    *o
                }
                _ => {
                    all.push(rest);
                    or
                }
            };
            return Some(Rc::new(Expr::List(all, or)));
        }
        None
    }

    /// Text between quotes.
    pub fn text(&mut self, s: &str) -> Option<Vec<Part>> {
        let parts = match percent_parts(s, true) {
            Ok(p) => p,
            Err(e) => {
                self.wrong(1000, || e);
                return None;
            }
        };
        // colours are read for the whole text, with a sign where the expressions are
        const HERE: char = '\u{E010}';
        let mut exprs = vec![];
        let mut plain = String::new();
        for (inside, t) in parts {
            if inside {
                // quotes inside may be doubled, as in the rest of the text
                let Some(e) = self.expr(&t, ANY).or_else(|| t.contains("\"\"").then(|| self.expr(&t.replace("\"\"", "\""), ANY))?) else {
                    self.wrong(900, || format!("I don't understand %{}% in the text", short(&t)));
                    return None;
                };
                exprs.push(e);
                plain.push(HERE);
            } else {
                plain += &t.replace(HERE, "");
            }
        }
        let plain = if exprs.is_empty() { text::format(&plain) } else { text::marked(&plain) };
        let mut out = vec![];
        let mut exprs = exprs.into_iter();
        let mut json = false;
        for (i, t) in plain.split(HERE).enumerate() {
            if i > 0 {
                out.extend(exprs.next().map(|e| if json { Part::Quoted(e) } else { Part::Expr(e) }));
            }
            for c in t.chars() {
                json = match c {
                    '\u{E000}' => true,
                    '\u{E001}' => false,
                    _ => json,
                };
            }
            if !t.is_empty() {
                out.push(Part::Text(t.into()));
            }
        }
        if out.is_empty() {
            out.push(Part::Text("".into()));
        }
        Some(out)
    }
    /// What stands between `{` and `}`.
    pub fn variable(&mut self, s: &str) -> Option<Var> {
        let mut s = s.trim();
        let local = s.starts_with('_');
        if local {
            s = &s[1..];
        }
        let list = s.ends_with("::*");
        if list {
            s = &s[..s.len() - 3];
        }
        let bad = match () {
            () if s.is_empty() => Some("a variable needs a name between { and }"),
            () if s.starts_with("::") || s.ends_with("::") || s.contains("::::") => Some("a part of the name of this variable is missing before or after ::"),
            () if outside_percent(s).contains('*') => Some("a * can only be at the end of the name of a variable, as in {list::*}"),
            () => None,
        };
        if let Some(b) = bad {
            self.wrong(1000, || format!("{b}: {{{}}}", short(s)));
            return None;
        }
        let parts = match percent_parts(s, false) {
            Ok(p) => p,
            Err(_) => {
                self.wrong(1000, || format!("a % is alone in the name of the variable {{{}}}", short(s)));
                return None;
            }
        };
        let mut name = vec![];
        for (inside, t) in parts {
            if inside {
                let Some(e) = self.expr(&t, ANY) else {
                    self.wrong(900, || format!("I don't understand %{}% in the name of the variable", short(&t)));
                    return None;
                };
                name.push(Part::Expr(e));
            } else if !t.is_empty() {
                name.push(Part::Text(t.to_lowercase().into()));
            }
        }
        Some(Var { name, local, list })
    }

    /// Everything whose meaning depends on where it stands.
    fn special(&mut self, s: &str, want: Ty) -> Option<Rc<Expr>> {
        let low = s.to_lowercase();
        let low = low.strip_prefix("the ").unwrap_or(&low);
        if let Some(e) = self.looped(low) {
            return Some(Rc::new(e));
        }
        if let Some(e) = self.argument(low) {
            return Some(Rc::new(e));
        }
        if let Some(e) = self.known(low, want) {
            return Some(e);
        }
        if !self.input.is_empty() {
            let e = match low {
                "input" => Some(Expr::Input),
                "input index" => Some(Expr::InputIndex),
                "reduced value" | "folded value" => Some(Expr::Reduced),
                _ => None,
            };
            if let Some(e) = e {
                return Some(Rc::new(e));
            }
            // `number input`
            if let Some((t, many)) = low.strip_suffix(" input").and_then(types::by_name) {
                return Some(Rc::new(Expr::As(Rc::new(Expr::Input), t, many)));
            }
        }
        const MAPS: [&str; 5] = [" transformed using ", " transformed with ", " reduced to ", " reduced with ", " reduced by "];
        if let Some((at, w)) = outside(s, &MAPS).last() {
            let list = self.expr(&s[..*at], ANY)?;
            let new = self.with_input(ty_of(&list), &s[at + w.len()..])?;
            return Some(Rc::new(if w.starts_with(" t") { Expr::Map(list, new) } else { Expr::Reduce(list, new) }));
        }
        if let Some(c) = low.strip_prefix("whether ").and_then(|c| self.cond(&s[s.len() - c.len()..])) {
            return Some(Rc::new(Expr::Test(Box::new(c))));
        }
        if let Some((at, w)) = outside(s, &[" where [", " that match [", " where input", " that match input"]).first() {
            let inner = s[at + w.len()..].trim_end().strip_suffix(']');
            let cond = if w.ends_with('[') { inner? } else { &s[at + w.len() - 5..] };
            let list = self.expr(&s[..*at], want)?;
            self.input.push(ty_of(&list));
            let memo = std::mem::take(&mut self.memo);
            let c = self.cond(cond);
            self.memo = memo;
            self.input.pop();
            return Some(Rc::new(Expr::Where(list, Box::new(c?))));
        }
        self.function(s)
    }
    /// Something that may contain `input`, with or without brackets around it.
    fn with_input(&mut self, ty: Ty, s: &str) -> Option<Rc<Expr>> {
        let s = s.trim();
        let s = s.strip_prefix('[').and_then(|s| s.strip_suffix(']')).unwrap_or(s);
        self.input.push(ty);
        let memo = std::mem::take(&mut self.memo);
        let e = self.expr(s, ANY);
        self.memo = memo;
        self.input.pop();
        e
    }
    /// `transform`, `filter` and `sort ... by`, which say something about every value of a list. True if it was one of them.
    fn list_effect(&mut self, s: &str, ops: &mut Vec<(Op, u32)>) -> bool {
        let low = s.to_lowercase();
        let (words, start): (&[&'static str], _) = match low.split_once(' ') {
            Some(("transform", _)) => (&[" using ", " with "], 10),
            Some(("sort", _)) => (&[" by ", " based on "], 5),
            _ => return false,
        };
        let Some((at, w)) = outside(s, words).first().copied().filter(|a| a.0 > start) else { return false };
        let mut list = s[start..at].trim();
        let mut down = false;
        for (order, d) in [(" in ascending order", false), (" in descending order", true)] {
            if let Some(l) = low[start..at].strip_suffix(order) {
                (list, down) = (&list[..l.len()], d);
            }
        }
        let Some(list) = self.expr(list, ANY).filter(|l| matches!(&**l, Expr::Var(v) if v.list)) else {
            self.wrong(600, || "only a list variable such as {list::*} fits there".into());
            return false;
        };
        let Some(new) = self.with_input(ANY, &s[at + w.len()..]) else { return false };
        self.push(ops, if start == 5 { Op::Sort(list, new, down) } else { Op::Transform(list, new) });
        true
    }
    fn known(&self, low: &str, want: Ty) -> Option<Rc<Expr>> {
        let bare = low.strip_prefix("event-").or(low.strip_prefix("event "));
        let name = bare.unwrap_or(low);
        let typed = types::by_name(name).filter(|t| !t.1).map(|t| t.0);
        if let Some((_, e)) = typed.and_then(|t| self.made.iter().rev().find(|m| m.0.has(t) || t == types::ENTITY && m.0.has(types::ENTITY))) {
            return Some(e.clone());
        }
        let event = self.event?;
        let make = |k: &crate::syntax::Known| Rc::new(Expr::Event(k.names[0], k.ty, k.many));
        let name = if ["me", "myself"].contains(&name) { "player" } else { name };
        if let Some(k) = event.known(name) {
            return Some(make(k));
        }
        if bare.is_some() || name == "location" || name == "world" {
            let t = typed?;
            if let Some(k) = event.knows.iter().find(|k| k.ty.has(t)) {
                return Some(make(k));
            }
            if t == types::LOC && want.has(types::LOC | types::BLOCK) {
                let k = event.knows.iter().find(|k| k.ty.fits(types::LOC))?;
                return Some(Rc::new(Expr::As(make(k), types::LOC, false)));
            }
            if t == types::WORLD {
                let k = event.knows.iter().find(|k| k.ty.fits(types::LOC))?;
                let def = self.table.expressions.iter().find(|e| e.ty == types::WORLD && e.row.patterns[0].slots.first().is_some_and(|s| s.ty.has(types::LOC)))?;
                return Some(Rc::new(Expr::Call(def, Call { args: vec![Some(make(k))], ..Call::default() })));
            }
            if t == types::PLAYER {
                let k = event.knows.iter().find(|k| k.ty.has(types::ENTITY))?;
                return Some(Rc::new(Expr::As(make(k), t, false)));
            }
        }
        None
    }
    fn looped(&mut self, low: &str) -> Option<Expr> {
        let mut rest = low;
        let mut what = Looped::Value;
        for (p, w) in [("previous ", Looped::Previous), ("next ", Looped::Next)] {
            if let Some(r) = rest.strip_prefix(p) {
                (rest, what) = (r, w);
            }
        }
        let rest = rest.strip_prefix("loop-").or(rest.strip_prefix("loop "))?;
        if rest.is_empty() || rest.contains(['\'', '"', '{', '%', '(']) {
            return None;
        }
        let (name, number) = match rest.rsplit_once(['-', ' ']) {
            Some((n, d)) if d.bytes().all(|b| b.is_ascii_digit()) => (n, d.parse::<usize>().ok()),
            _ => (rest, None),
        };
        if self.loops.is_empty() {
            self.wrong(500, || format!("loop-{rest} only works inside a loop"));
            return None;
        }
        let index = name == "index" || name == "key";
        if index || ["counter", "iteration", "count"].contains(&name) {
            what = if index { Looped::Index } else { Looped::Count };
        }
        let general = what == Looped::Index || what == Looped::Count || name == "value" || name == "object";
        let typed = types::by_name(name);
        let fits: Vec<usize> = (0..self.loops.len())
            .filter(|i| {
                let l = &self.loops[*i];
                general || l.words.split(' ').any(|w| w == name || w.strip_suffix('s') == Some(name)) || typed.is_some_and(|t| if l.from_variable { true } else { l.ty.has(t.0) })
            })
            .collect();
        let at = match number {
            Some(n) => fits.get(n.checked_sub(1)?).copied(),
            None => fits.last().copied(),
        };
        let Some(at) = at else {
            self.wrong(500, || format!("no loop around this line has a loop-{rest}; try loop-value"));
            return None;
        };
        let l = &self.loops[at];
        let ty = match what {
            Looped::Index => types::TEXT,
            Looped::Count => types::NUM,
            _ => match typed {
                Some(t) if l.from_variable && !general => t.0,
                _ => l.ty,
            },
        };
        Some(Expr::Loop(at, what, ty))
    }
    fn argument(&mut self, low: &str) -> Option<Expr> {
        let words: Vec<&str> = low.split([' ', '-']).collect();
        let arg = |w: &str| ["arg", "argument"].contains(&w);
        let number = match words[..] {
            [w] if arg(w) => 0,
            ["args" | "arguments"] => usize::MAX,
            ["all" | "command", "args" | "arguments"] | ["all", "the", "args" | "arguments"] => usize::MAX,
            ["last", w] if arg(w) => self.args.len(),
            [n, w] if arg(w) && ordinal(n).is_some() => ordinal(n)?,
            [w, n] if arg(w) => match n.parse::<usize>() {
                Ok(n) => n,
                Err(_) => {
                    let t = types::by_name(n)?.0;
                    self.args.iter().position(|a| a.ty.has(t))? + 1
                }
            },
            [t, w] if arg(w) => self.args.iter().position(|a| types::by_name(t).is_some_and(|t| a.ty.has(t.0)))? + 1,
            [w, t, n] if arg(w) => {
                let (t, n) = (types::by_name(t)?.0, n.parse::<usize>().ok()?);
                self.args.iter().enumerate().filter(|a| a.1.ty.has(t)).nth(n.checked_sub(1)?)?.0 + 1
            }
            _ => return None,
        };
        let count = self.args.len();
        if count == 0 {
            self.wrong(500, || "there are no arguments here: only commands with something like <text> after their name have them".into());
            return None;
        }
        if number == usize::MAX {
            return Some(Expr::Args(self.args.iter().fold(Ty(0), |t, a| t | a.ty)));
        }
        if number == 0 && count > 1 {
            self.wrong(500, || format!("this command has {count} arguments; say which one with arg-1, arg-2 and so on"));
            return None;
        }
        let at = number.max(1) - 1;
        let Some(a) = self.args.get(at) else {
            self.wrong(500, || format!("this command has no argument {number}, only {count}"));
            return None;
        };
        Some(Expr::Arg(at, a.ty, a.many))
    }
    fn function(&mut self, s: &str) -> Option<Rc<Expr>> {
        let open = s.find('(')?;
        let name = &s[..open];
        if !is_name(name) || Input::new(s.into()).end_of(open) != Some(s.len()) {
            return None;
        }
        let inside = &s[open + 1..s.len() - 1];
        let mut given = vec![];
        let mut start = 0;
        for (at, _) in outside(inside, &[","]) {
            given.push(&inside[start..at]);
            start = at + 1;
        }
        if !inside.trim().is_empty() {
            given.push(&inside[start..]);
        }
        let built_in = self.table.functions.iter().find(|f| f.name.eq_ignore_ascii_case(name));
        let signature = (self.functions)(name).or_else(|| crate::script::signature_of(built_in?).ok().map(Rc::new));
        let Some(f) = signature else {
            let known = self.table.functions.iter().map(|f| f.name.to_owned()).chain(crate::script::function_names());
            let near = known.map(|n| (names::distance(&n.to_lowercase(), &name.to_lowercase()), n)).filter(|d| d.0 <= 2).min();
            self.wrong(800, || match near {
                Some((_, n)) => format!("there is no function {name}(); did you mean {n}()?"),
                None => format!("there is no function {name}()"),
            });
            return None;
        };
        // max({numbers::*}, 5) fills one list
        let only_list = f.parameters.len() == 1 && f.parameters[0].many;
        let mut args: Vec<Option<Rc<Expr>>> = vec![None; f.parameters.len()];
        if only_list && given.len() > 1 {
            let mut all = vec![];
            for g in &given {
                all.push(self.function_arg(name, &f.parameters[0], g)?);
            }
            args[0] = Some(Rc::new(Expr::List(all, false)));
        } else {
            for (i, g) in given.iter().enumerate() {
                let named = g.split_once(':').filter(|n| is_name(n.0.trim()) && !n.1.starts_with(':'));
                let (at, g) = match named.and_then(|n| Some((f.parameters.iter().position(|p| p.name == n.0.trim().to_lowercase())?, n.1))) {
                    Some(n) => n,
                    None => (i, *g),
                };
                let Some(p) = f.parameters.get(at) else {
                    self.wrong(800, || format!("the function {name}() takes {} arguments, not {}", f.parameters.len(), given.len()));
                    return None;
                };
                args[at] = Some(self.function_arg(name, p, g)?);
            }
        }
        if let Some((p, _)) = f.parameters.iter().zip(&args).find(|(p, a)| p.default.is_none() && !p.optional && a.is_none()) {
            self.wrong(800, || format!("the function {name}() also needs \"{}\"", p.name));
            return None;
        }
        Some(Rc::new(match built_in {
            Some(b) if (self.functions)(name).is_none() => {
                args.iter_mut().zip(&f.parameters).filter(|a| a.0.is_none()).for_each(|(a, p)| *a = p.default.clone());
                Expr::BuiltIn(b, args)
            }
            _ => {
                let (ty, many) = f.returns.unwrap_or((ANY, false));
                Expr::Function(f.name.clone(), args, ty, many)
            }
        }))
    }
    fn function_arg(&mut self, name: &str, p: &crate::script::Parameter, text: &str) -> Option<Rc<Expr>> {
        let Some(e) = self.expr(text, p.ty) else {
            self.wrong(700, || format!("in {name}(): {}", self_message(text.trim(), p.ty)));
            return None;
        };
        if !p.many && is_many(&e) {
            self.wrong(800, || format!("the function {name}() takes only one value for \"{}\"", p.name));
            return None;
        }
        Some(e)
    }

    // ---- conditions ----

    pub fn cond(&mut self, s: &str) -> Option<Cond> {
        let s = s.trim();
        if s.is_empty() || self.budget == 0 || self.depth > 24 {
            return None;
        }
        self.depth += 1;
        self.budget -= 1;
        let c = self.new_cond(s);
        self.depth -= 1;
        c
    }
    fn new_cond(&mut self, s: &str) -> Option<Cond> {
        let input = Input::new(s.into());
        if s.starts_with('(') && input.end_of(0) == Some(s.len()) {
            return self.cond(&s[1..s.len() - 1]);
        }
        let low = s.to_lowercase();
        for (row, pattern) in self.table.find_conditions(&low) {
            let def = &self.table.conditions[row];
            if let Some(call) = self.row(&def.row, pattern, &input) {
                return Some(Cond::Call(def, call));
            }
        }
        for (words, or) in [([" or ", " || "], true), ([" and ", " && "], false)] {
            for (at, w) in outside(s, &words) {
                self.quiet += 1;
                let both = self.cond(&s[..at]).and_then(|a| Some((a, self.cond(&s[at + w.len()..])?)));
                self.quiet -= 1;
                if let Some((a, b)) = both {
                    return Some(if or { Cond::Any(vec![a, b]) } else { Cond::All(vec![a, b]) });
                }
            }
        }
        for n in ["not ", "!"] {
            if low.starts_with(n) {
                return self.cond(&s[n.len()..]).map(|c| Cond::Not(Box::new(c)));
            }
        }
        // true, {variable} or a function that says yes or no
        let e = self.expr(s, types::BOOL)?;
        (!is_many(&e)).then_some(Cond::Value(e))
    }

    // ---- lines ----

    /// Understands lines and adds what they do. Gives the places of conditions that end this part when they aren't true.
    pub fn block(&mut self, nodes: &[Node], ops: &mut Vec<(Op, u32)>) -> Vec<usize> {
        let mut fails = vec![];
        let mut i = 0;
        while i < nodes.len() {
            let n = &nodes[i];
            self.start(n.line);
            i += 1;
            if n.section {
                i = self.section(nodes, i - 1, ops);
            } else {
                self.statement(n, ops, &mut fails);
            }
        }
        fails
    }
    /// For places that aren't known yet.
    const LATER: usize = usize::MAX;
    fn push(&self, ops: &mut Vec<(Op, u32)>, op: Op) -> usize {
        ops.push((op, self.line));
        ops.len() - 1
    }
    fn aim(ops: &mut [(Op, u32)], at: usize, to: usize) {
        match &mut ops[at].0 {
            Op::Unless(_, t) | Op::Jump(t) | Op::Loop(_, t, ..) | Op::Times(_, t) | Op::Later(_, t) => *t = to,
            _ => {}
        }
    }

    fn statement(&mut self, n: &Node, ops: &mut Vec<(Op, u32)>, fails: &mut Vec<usize>) {
        let mut cant = None;
        let s = n.text.as_str();
        let input = Input::new(s.into());
        let low = s.to_lowercase();
        for (row, pattern) in self.table.find_effects(&low) {
            let def = &self.table.effects[row];
            if let Some(call) = self.row(&def.row, pattern, &input) {
                // `remove speed from player` is no change of a variable, but there is another row for it
                if let Effect::Change(mode, target, new) = &def.effect {
                    let arg = |n: usize| call.args.get(n).cloned().flatten();
                    if let Some(Err(e)) = arg(*target).map(|t| self.can_change(&t, *mode, new.and_then(arg).as_deref())) {
                        cant.get_or_insert(e);
                        continue;
                    }
                }
                self.effect(def, call, s, ops);
                return;
            }
        }
        if self.list_effect(s, ops) {
            return;
        }
        if let Some(e) = cant {
            return self.problem(e, None);
        }
        if let Some(e) = self.function(s) {
            self.push(ops, Op::Call(e));
            return;
        }
        if let Some(c) = self.cond(s) {
            fails.push(self.push(ops, Op::Unless(c, Self::LATER)));
            return;
        }
        if self.budget == 0 {
            self.problem("this line is too complicated", Some("put parts of it into variables first".into()));
            return;
        }
        if low.starts_with("if ") || low.starts_with("loop ") || low.starts_with("while ") || low == "else" || low.starts_with("else if ") {
            self.problem("a colon is missing at the end of this line", None);
            return;
        }
        self.not_understood("line", s);
    }

    fn effect(&mut self, def: &'static crate::syntax::EffectDef, mut call: Call, s: &str, ops: &mut Vec<(Op, u32)>) {
        let arg = |call: &mut Call, n: usize| call.args.get_mut(n).and_then(Option::take);
        match &def.effect {
            Effect::Run(_) => {
                if call.tags.contains(&"cancel") {
                    match self.event {
                        Some(e) if e.cancel => {
                            if self.waited {
                                self.warn("the event is over after waiting, so cancelling it does nothing here; do it before the wait");
                            }
                        }
                        Some(e) if !e.knows.is_empty() || e.source != crate::syntax::Source::None => {
                            return self.problem("this event can't be cancelled", None);
                        }
                        _ => return self.problem("there is no event to cancel here", None),
                    }
                }
                self.push(ops, Op::Effect(def, call));
            }
            Effect::Change(mode, target, new) => {
                let (Some(target), new) = (arg(&mut call, *target), new.and_then(|n| arg(&mut call, n))) else { return };
                if let Err(e) = self.can_change(&target, *mode, new.as_deref()) {
                    return self.problem(e, None);
                }
                self.push(ops, Op::Change(*mode, target, new));
            }
            Effect::Wait => {
                self.waited = true;
                if let Some(t) = arg(&mut call, 0) {
                    self.push(ops, Op::Wait(t));
                }
            }
            Effect::WaitUntil => {
                self.waited = true;
                let Some(text) = call.texts.first().cloned() else { return };
                let Some(c) = self.cond(&text) else { return self.not_understood("condition", &text) };
                self.push(ops, Op::WaitUntil(c, arg(&mut call, 0), call.tags.contains(&"while")));
            }
            Effect::Stop => drop(self.push(ops, Op::Stop)),
            Effect::Return => {
                let Some(v) = arg(&mut call, 0) else { return };
                match self.returns {
                    None => return self.problem("only functions can return something", Some("use \"stop\" to end here".into())),
                    Some(None) => return self.problem("this function doesn't say what it returns", Some("put \":: number\" or another type at the end of its first line".into())),
                    Some(Some((ty, many))) => {
                        let t = ty_of(&v);
                        if !t.fits(ty) {
                            return self.problem(format!("this function returns {}, not {}", an(&ty.to_string()), an(&t.to_string())), None);
                        }
                        if !many && is_many(&v) {
                            return self.problem("this function returns only one value", Some("write the type in its first line as a plural, such as \":: numbers\"".into()));
                        }
                    }
                }
                self.push(ops, Op::Return(Some(v)));
            }
            Effect::Continue | Effect::Exit => self.leave(matches!(def.effect, Effect::Continue), &call, ops),
            Effect::DoIf => {
                let (Some(what), Some(cond)) = (call.texts.first(), call.texts.get(1)) else { return };
                let Some(c) = self.cond(cond) else { return self.not_understood("condition", cond) };
                let at = self.push(ops, Op::Unless(c, Self::LATER));
                let node = Node { line: self.line, text: what.to_string(), section: false, children: vec![] };
                let fails = self.block(std::slice::from_ref(&node), ops);
                let end = ops.len();
                fails.into_iter().chain([at]).for_each(|f| Self::aim(ops, f, end));
            }
        }
        let _ = s;
    }
    fn can_change(&mut self, target: &Expr, mode: Mode, new: Option<&Expr>) -> Result<(), String> {
        let what = match mode {
            Mode::Set => "set",
            Mode::Add => "added to",
            Mode::Remove | Mode::RemoveAll => "removed from",
            Mode::Delete => "deleted",
            Mode::Reset => "reset",
        };
        let new_ty = new.map(ty_of);
        match target {
            Expr::Var(v) => {
                if mode == Mode::Set && !v.list && new.is_some_and(|n| is_many(n) && !matches!(n, Expr::Call(d, _) if d.many == Many::Unknown)) {
                    return Err("one variable can't hold several values; use a list such as {name::*}".into());
                }
                Ok(())
            }
            Expr::List(all, _) => all.iter().try_for_each(|t| self.can_change(t, mode, new)),
            Expr::As(e, ..) => self.can_change(e, mode, new),
            Expr::Call(def, _) if def.change.is_some() => {
                let ty = def.change.as_ref().map_or(ANY, |c| c.0);
                match new_ty {
                    Some(t) if !t.fits(ty) => Err(format!("this can only be {what} {}, not {}", an(&ty.to_string()), an(&t.to_string()))),
                    _ => Ok(()),
                }
            }
            Expr::Event(name, ty, _) if self.event.and_then(|e| e.known(name)).is_some_and(|k| k.settable) => {
                if self.waited {
                    self.warn("the event is over after waiting, so changing this does nothing here; do it before the wait");
                }
                match new_ty {
                    Some(t) if !t.fits(*ty) => Err(format!("this can only be {what} {}, not {}", an(&ty.to_string()), an(&t.to_string()))),
                    _ => Ok(()),
                }
            }
            e => {
                if crate::change::can_change(ty_of(e), mode, new_ty) {
                    Ok(())
                } else {
                    let what = match mode {
                        Mode::Add => "have something added",
                        Mode::Remove | Mode::RemoveAll => "have something removed",
                        Mode::Set => "be set to this",
                        _ => what,
                    };
                    Err(format!("{} can't {}{what}", an(&ty_of(e).to_string()), if mode == Mode::Delete || mode == Mode::Reset { "be " } else { "" }))
                }
            }
        }
    }
    /// `exit loop`, `stop 2 sections`, `continue this loop`.
    fn leave(&mut self, go_on: bool, call: &Call, ops: &mut Vec<(Op, u32)>) {
        let n = match call.args.first().and_then(|a| a.as_deref()) {
            Some(Expr::Lit(v)) => v[0].num().unwrap_or(1.0).max(1.0) as usize,
            _ => 1,
        };
        let loops_only = go_on || call.tags.contains(&"loop");
        let all = call.tags.contains(&"all");
        let ifs_only = call.tags.contains(&"if");
        let fits: Vec<usize> = (0..self.scopes.len()).filter(|i| if loops_only { self.scopes[*i].is_loop } else { !ifs_only || !self.scopes[*i].is_loop }).collect();
        // `continue 1st loop` counts from outside, everything else from inside
        let at = if all { fits.first() } else if go_on && call.args.first().is_some_and(Option::is_some) { fits.get(n - 1) } else { fits.len().checked_sub(n).and_then(|i| fits.get(i)) };
        let Some(&at) = at else {
            let what = if loops_only { "loop" } else { "section" };
            return self.problem(format!("there {} around this line", if fits.is_empty() { format!("is no {what}") } else { format!("are only {} {what}s", fits.len()) }), None);
        };
        let running = self.scopes[at + usize::from(go_on)..].iter().filter(|s| s.runs).count();
        if running > 0 {
            self.push(ops, Op::Leave(running));
        }
        let jump = self.push(ops, Op::Jump(Self::LATER));
        if go_on { self.scopes[at].continues.push(jump) } else { self.scopes[at].exits.push(jump) }
    }
    fn enter(&mut self, is_loop: bool, runs: bool) {
        self.scopes.push(Scope { is_loop, runs, exits: vec![], continues: vec![] });
    }

    /// A line with lines below it. Gives the number of the line after everything that belongs to it.
    fn section(&mut self, nodes: &[Node], at: usize, ops: &mut Vec<(Op, u32)>) -> usize {
        let n = &nodes[at];
        let input = Input::new(n.text.as_str().into());
        let low = n.text.to_lowercase();
        if n.children.is_empty() {
            self.warn("this section is empty");
        }
        for (row, pattern) in self.table.find_sections(&low) {
            let def = &self.table.sections[row];
            self.looping = true;
            let call = self.row(&def.row, pattern, &input);
            self.looping = false;
            let Some(call) = call else { continue };
            // `loop all diamonds in player's inventory` has the same words
            if def.section == Section::ForEach && n.text.starts_with("loop") && !matches!(call.args.first(), Some(Some(a)) if matches!(**a, Expr::Var(_))) {
                continue;
            }
            match def.section {
                Section::If | Section::IfAll | Section::IfAny => return self.if_chain(nodes, at, ops),
                Section::ElseIf | Section::ElseIfAll | Section::ElseIfAny | Section::Else | Section::Then => {
                    self.problem(format!("\"{}\" must come right after an \"if\" section", short(&n.text)), None);
                    return at + 1;
                }
                s => {
                    self.loop_section(s, call, n, ops);
                    return at + 1;
                }
            }
        }
        for (row, pattern) in self.table.find_effects(&low) {
            let def = &self.table.effects[row];
            if matches!(def.effect, Effect::Wait) {
                if let Some(call) = self.row(&def.row, pattern, &input) {
                    self.later(call, n, ops);
                    return at + 1;
                }
            }
            let Some(last) = def.body else { continue };
            let Some(call) = self.row(&def.row, pattern, &input) else { continue };
            self.effect(def, call, &n.text, ops);
            // keep what was made in a hidden variable
            let var = |p: &Self| Expr::Var(Var { name: vec![Part::Text(format!("#made{}", p.made.len()).into())], local: true, list: false });
            self.push(ops, Op::Change(Mode::Set, Rc::new(var(self)), Some(Rc::new(Expr::Last(last)))));
            let ty = match last {
                "item" => types::ENTITY | types::ITEM,
                "bar" => types::BAR,
                "menu" => types::INV,
                _ => types::ENTITY,
            };
            self.made.push((ty, Rc::new(var(self))));
            self.enter(false, false);
            let fails = self.block(&n.children, ops);
            let s = self.scopes.pop();
            self.made.pop();
            let end = ops.len();
            fails.into_iter().chain(s.into_iter().flat_map(|s| s.exits)).for_each(|f| Self::aim(ops, f, end));
            return at + 1;
        }
        // `filter {list::*} to match:` with conditions below
        let ends = [(" to match any", true), (" to match all", false), (" to match", false)];
        if let Some((list, any)) = ends.iter().find_map(|(e, any)| Some((low.strip_prefix("filter ")?.strip_suffix(e)?, *any))) {
            let list = self.expr(&n.text[7..7 + list.len()], ANY);
            let Some(list) = list.filter(|l| matches!(&**l, Expr::Var(v) if v.list)) else {
                self.problem("only a list variable such as {list::*} can be filtered", None);
                return at + 1;
            };
            self.input.push(ANY);
            self.memo.clear();
            let mut all = vec![];
            for n in &n.children {
                self.start(n.line);
                match self.cond(&n.text) {
                    Some(c) => all.push(c),
                    None => self.not_understood("this condition", &n.text),
                }
            }
            self.input.pop();
            self.memo.clear();
            self.push(ops, Op::Filter(list, if any { Cond::Any(all) } else { Cond::All(all) }));
            return at + 1;
        }
        // a condition with a colon is an if
        self.if_chain(nodes, at, ops)
    }
    /// `wait 5 seconds:`. The lines below run on their own, so they can't leave the loops around or give something back.
    fn later(&mut self, mut call: Call, n: &Node, ops: &mut Vec<(Op, u32)>) {
        let Some(time) = call.args.first_mut().and_then(Option::take) else { return };
        let start = self.push(ops, Op::Later(time, Self::LATER));
        let (scopes, waited, returns) = (std::mem::take(&mut self.scopes), self.waited, self.returns.take());
        self.waited = true;
        let fails = self.block(&n.children, ops);
        (self.scopes, self.waited, self.returns) = (scopes, waited, returns);
        self.line = n.line;
        let stop = self.push(ops, Op::Stop);
        fails.into_iter().for_each(|f| Self::aim(ops, f, stop));
        let end = ops.len();
        Self::aim(ops, start, end);
    }
    fn if_chain(&mut self, nodes: &[Node], mut at: usize, ops: &mut Vec<(Op, u32)>) -> usize {
        let mut ends = vec![];
        let mut first = true;
        let mut complete = false;
        while let Some(n) = nodes.get(at).filter(|n| n.section) {
            let low = n.text.to_lowercase();
            let words: Vec<&str> = low.split_whitespace().collect();
            let (text, is_else) = match words[..] {
                ["else", "if", ..] => (n.text[low.find("if").unwrap_or(0) + 2..].trim(), true),
                ["else"] => ("", true),
                ["if", ..] => (n.text[2..].trim(), false),
                _ => (n.text.trim(), false),
            };
            if is_else == first || complete {
                break;
            }
            self.start(n.line);
            first = false;
            let mut body = n;
            let mut skip = None;
            let kind = text.to_lowercase();
            if words.as_slice() == ["else"] {
                complete = true;
            } else if ["all", "any", "", "at least one", "at least one of", "any of", "all of"].contains(&kind.as_str()) {
                // each line below is a condition
                let mut all = vec![];
                for c in &n.children {
                    self.start(c.line);
                    match self.cond(&c.text) {
                        Some(c) => all.push(c),
                        None => self.not_understood("condition", &c.text),
                    }
                }
                self.line = n.line;
                let any = kind.contains("any") || kind.contains("one");
                skip = Some(self.push(ops, Op::Unless(if any { Cond::Any(all) } else { Cond::All(all) }, Self::LATER)));
                match nodes.get(at + 1).filter(|t| t.section && t.text.to_lowercase().starts_with("then")) {
                    Some(t) => {
                        body = t;
                        at += 1;
                    }
                    None => self.problem("after the conditions a \"then:\" section is needed", None),
                }
            } else {
                match self.cond(text) {
                    Some(c) => skip = Some(self.push(ops, Op::Unless(c, Self::LATER))),
                    None if words.first() == Some(&"if") || is_else => self.not_understood("condition", text),
                    None => self.not_understood("section", text),
                }
            }
            at += 1;
            self.enter(false, false);
            let fails = self.block(&body.children, ops);
            let scope = self.scopes.pop();
            ends.extend(fails.into_iter().chain(scope.into_iter().flat_map(|s| s.exits)));
            self.line = n.line;
            ends.push(self.push(ops, Op::Jump(Self::LATER)));
            if let Some(s) = skip {
                let here = ops.len();
                Self::aim(ops, s, here);
            }
        }
        let end = ops.len();
        ends.into_iter().for_each(|e| Self::aim(ops, e, end));
        at
    }
    fn loop_section(&mut self, kind: Section, mut call: Call, n: &Node, ops: &mut Vec<(Op, u32)>) {
        let arg = |call: &mut Call, n: usize| call.args.get_mut(n).and_then(Option::take);
        let mut later = vec![];
        if kind == Section::While || kind == Section::DoWhile {
            let Some(text) = call.texts.first().cloned() else { return };
            let Some(c) = self.cond(&text) else { return self.not_understood("condition", &text) };
            let start = ops.len();
            if kind == Section::While {
                later.push(self.push(ops, Op::Unless(c, Self::LATER)));
                self.finish_loop(n, ops, start, None, later);
            } else {
                self.finish_loop(n, ops, start, Some(c), later);
            }
            return;
        }
        let as_var = |e: Option<Rc<Expr>>| -> Result<Option<Rc<Var>>, ()> {
            match e.map(UnwrapExpr::unwrap_or_clone_expr) {
                None => Ok(None),
                Some(Expr::Var(v)) if !v.list => Ok(Some(Rc::new(v))),
                Some(_) => Err(()),
            }
        };
        let (what, value, index) = match kind {
            Section::Times | Section::Loop => (arg(&mut call, 0), None, None),
            Section::ForEach => (arg(&mut call, 1), arg(&mut call, 0), None),
            _ => (arg(&mut call, 2), arg(&mut call, 1), arg(&mut call, 0)),
        };
        // variables in the memo are shared
        self.memo.clear();
        let Some(what) = what else { return };
        let (Ok(value), Ok(index)) = (as_var(value), as_var(index)) else {
            return self.problem("the values of the loop go into a variable, such as {_value}", None);
        };
        let ty = if kind == Section::Times { types::NUM } else { ty_of(&what) };
        if kind != Section::Times && !is_many(&what) {
            self.problem("there is only one value to loop", Some("lists end with ::*, as in {list::*}; to repeat something write \"loop 5 times\"".into()));
        }
        self.loops.push(LoopInfo { ty, from_variable: ty == ANY, words: call_words(&n.text) });
        later.push(match kind {
            Section::Times => self.push(ops, Op::Times(what, Self::LATER)),
            _ => self.push(ops, Op::Loop(what, Self::LATER, value.clone(), index.clone())),
        });
        let start = ops.len();
        self.enter(true, true);
        let fails = self.block(&n.children, ops);
        let s = self.scopes.pop().expect("the scope from above");
        let next = ops.len();
        self.line = n.line;
        self.push(ops, Op::Next(start, value, index));
        fails.into_iter().chain(s.continues).for_each(|f| Self::aim(ops, f, next));
        let end = ops.len();
        later.into_iter().chain(s.exits).for_each(|f| Self::aim(ops, f, end));
        self.loops.pop();
    }
    /// The body of a `while`.
    fn finish_loop(&mut self, n: &Node, ops: &mut Vec<(Op, u32)>, start: usize, after: Option<Cond>, mut later: Vec<usize>) {
        self.enter(true, false);
        let fails = self.block(&n.children, ops);
        let s = self.scopes.pop().expect("the scope from above");
        let next = ops.len();
        self.line = n.line;
        if let Some(c) = after {
            later.push(self.push(ops, Op::Unless(c, Self::LATER)));
        }
        self.push(ops, Op::Jump(start));
        fails.into_iter().chain(s.continues).for_each(|f| Self::aim(ops, f, next));
        let end = ops.len();
        later.into_iter().chain(s.exits).for_each(|f| Self::aim(ops, f, end));
    }

    /// Finds the event of a line such as `on break of stone`.
    pub fn event_line(&mut self, s: &str) -> Vec<(&'static EventDef, Call)> {
        // `on damage of player` means any player, not the one of the event before
        self.event = None;
        self.memo.clear();
        let mut s = s.trim();
        if s.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("on ")) {
            s = s[3..].trim();
        }
        if let Some((at, _)) = outside(s, &[" with priority "]).first() {
            s = &s[..*at];
        }
        if let Some(e) = self.one_event(s) {
            return vec![e];
        }
        // `on break or place`
        let mut start = 0;
        let mut all = vec![];
        for (at, len) in outside(s, &[" or "]).into_iter().map(|(at, w)| (at, w.len())).chain([(s.len(), 0)]) {
            all.push(self.one_event(s[start..at].trim().trim_start_matches("on ")));
            start = at + len;
        }
        if let Some(all) = all.into_iter().collect::<Option<Vec<_>>>() {
            return all;
        }
        self.not_understood("event", s);
        vec![]
    }
    fn one_event(&mut self, s: &str) -> Option<(&'static EventDef, Call)> {
        let input = Input::new(s.into());
        self.table.find_events(&s.to_lowercase()).into_iter().find_map(|(row, pattern)| {
            let def = &self.table.events[row];
            Some((def, self.row(&def.row, pattern, &input)?))
        })
    }

    // ---- hints ----

    /// Guesses what was meant.
    fn hint(&mut self, line: &str) -> Option<String> {
        self.quiet += 1;
        let h = self.find_hint(line);
        self.quiet -= 1;
        h.map(|h| format!("did you mean \"{h}\"?"))
    }
    fn understood(&mut self, line: &str) -> bool {
        self.memo.clear();
        self.budget = 800;
        let input = Input::new(line.into());
        let low = line.to_lowercase();
        self.table.find_effects(&low).into_iter().any(|(r, p)| self.row(&self.table.effects[r].row, p, &input).is_some()) || self.cond(line).is_some() || {
            let event = low.strip_prefix("on ").unwrap_or(&low).to_owned();
            let input = Input::new(event.as_str().into());
            self.table.find_events(&event).into_iter().any(|(r, p)| self.row(&self.table.events[r].row, p, &input).is_some())
        }
    }
    fn find_hint(&mut self, line: &str) -> Option<String> {
        if line.len() > 400 {
            return None;
        }
        let vocabulary = vocabulary();
        // the words outside of quotes and variables
        let mut spans = vec![];
        let b = line.as_bytes();
        let mut i = 0;
        while i < b.len() {
            i = match b[i] {
                b'"' => string_end(line, i).unwrap_or(b.len()),
                b'{' => variable_end(line, i).unwrap_or(b.len()),
                c if c.is_ascii_alphabetic() => {
                    let e = b[i..].iter().position(|c| !c.is_ascii_alphabetic()).map_or(b.len(), |n| i + n);
                    spans.push((i, e));
                    e
                }
                _ => i + 1,
            };
        }
        let mut tries = 0;
        for (a, z) in spans.iter().copied().filter(|s| s.1 - s.0 > 2) {
            let word = line[a..z].to_lowercase();
            let known = vocabulary.contains(word.as_str());
            let mut near: Vec<(usize, &str)> =
                vocabulary.iter().filter(|v| v.len().abs_diff(word.len()) <= 2 && ***v != *word).map(|v| (names::distance(v, &word), &**v)).filter(|d| d.0 <= if word.len() > 4 && !known { 2 } else { 1 }).collect();
            near.sort();
            for (_, v) in near.into_iter().take(6) {
                tries += 1;
                let new = format!("{}{v}{}", &line[..a], &line[z..]);
                if self.understood(&new) {
                    return Some(new);
                }
                if tries > 25 {
                    return None;
                }
            }
        }
        // a quote is missing
        if line.matches('"').count() % 2 == 1 && self.understood(&format!("{line}\"")) {
            return Some(format!("{line}\""));
        }
        // the row with the most words in common
        let words: Vec<String> = spans.iter().map(|(a, z)| line[*a..*z].to_lowercase()).collect();
        let t = self.table;
        let rows = t.effects.iter().map(|r| &r.row).chain(t.conditions.iter().map(|r| &r.row)).chain(t.events.iter().map(|r| &r.row));
        let score = |r: &Row| {
            let own: Vec<&str> = r.patterns.iter().flat_map(|p| crate::pattern::words(p.source)).collect();
            words.iter().filter(|w| w.len() > 2 && own.contains(&w.as_str())).map(String::len).sum::<usize>()
        };
        let best = rows.map(|r| (score(r), r)).max_by_key(|x| x.0)?;
        (best.0 >= 5).then(|| best.1.example.lines().next().unwrap_or_default().trim().to_owned())
    }
}
trait UnwrapExpr {
    fn unwrap_or_clone_expr(self) -> Expr;
}
impl UnwrapExpr for Rc<Expr> {
    fn unwrap_or_clone_expr(self) -> Expr {
        // only variables are needed again
        match Rc::try_unwrap(self) {
            Ok(e) => e,
            Err(e) => match &*e {
                Expr::Var(v) => Expr::Var(v.copy()),
                _ => Expr::Input,
            },
        }
    }
}
impl Var {
    pub fn copy(&self) -> Var {
        let part = |p: &Part| match p {
            Part::Text(t) => Part::Text(t.clone()),
            Part::Expr(e) => Part::Expr(e.clone()),
            Part::Quoted(e) => Part::Quoted(e.clone()),
        };
        Var { name: self.name.iter().map(part).collect(), local: self.local, list: self.list }
    }
}

/// The names of things in a loop line: `all blocks in radius 5` gives `blocks`.
fn call_words(line: &str) -> String {
    line.to_lowercase().replace(['(', ')', ','], " ")
}
/// The parts of a name that aren't between percent signs.
fn outside_percent(s: &str) -> String {
    percent_parts(s, false).map(|p| p.into_iter().filter(|p| !p.0).map(|p| p.1).collect()).unwrap_or_default()
}
fn self_message(text: &str, ty: Ty) -> String {
    let mut m = format!("I don't understand \"{}\"", short(text));
    if ty != ANY {
        m += &format!(", {} is needed there", an(&ty.to_string()));
    }
    let near = if ty.has(types::ITEM) { names::closest(gourd_plugin::NameKind::Item, text) } else { None };
    let near = near.or_else(|| if ty.has(types::KIND) { names::closest(gourd_plugin::NameKind::Entity, text) } else { None });
    if let Some(n) = near {
        m += &format!("; did you mean \"{}\"?", n.replace('_', " "));
    }
    m
}
/// All words of the table.
fn vocabulary() -> Rc<std::collections::BTreeSet<String>> {
    thread_local!(static WORDS: RefCell<Option<Rc<std::collections::BTreeSet<String>>>> = const { RefCell::new(None) });
    WORDS.with_borrow_mut(|w| {
        w.get_or_insert_with(|| {
            fn collect(els: &[crate::pattern::El], out: &mut std::collections::BTreeSet<String>) {
                use crate::pattern::El;
                for e in els {
                    match e {
                        El::Lit(l) => out.extend(crate::pattern::words(l).filter(|w| w.len() > 1).map(str::to_owned)),
                        El::Choice(c) => c.iter().for_each(|b| collect(b, out)),
                        _ => {}
                    }
                }
            }
            let t = Table::all();
            let mut out = std::collections::BTreeSet::new();
            let rows = t.effects.iter().map(|r| &r.row).chain(t.conditions.iter().map(|r| &r.row)).chain(t.expressions.iter().map(|r| &r.row));
            for r in rows.chain(t.events.iter().map(|r| &r.row)) {
                r.patterns.iter().for_each(|p| collect(&p.els, &mut out));
                // endings that are optional are words of their own there; examples have the whole words
                out.extend(crate::pattern::words(r.example).filter(|w| w.len() > 2 && w.bytes().all(|b| b.is_ascii_lowercase())).map(str::to_owned));
            }
            out.extend(t.events.iter().flat_map(|e| e.knows.iter()).flat_map(|k| k.names.iter()).map(|n| n.to_string()));
            Rc::new(out)
        })
        .clone()
    })
}

/// A value that is written out, for defaults and such.
pub fn literal(s: &str, ty: Ty) -> Option<Value> {
    literals(s, ty).into_iter().next()
}
