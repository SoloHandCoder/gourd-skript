//! Files with scripts: their events, commands, functions, options and variables.
use crate::names;
use crate::parse::{ArgInfo, Node, Parser, Problem, nodes, put_options};
use crate::run::{Call, Code, Event, Expr, Part, Run, VARS};
use crate::syntax::{EventDef, FunctionDef, Source, Table};
use crate::types::{self, Ty};
use crate::value::{self, Value, Vals};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug)]
pub struct Parameter {
    pub name: String,
    pub ty: Ty,
    pub many: bool,
    pub optional: bool,
    pub default: Option<Rc<Expr>>,
}
/// The first line of a function.
#[derive(Debug)]
pub struct Signature {
    pub name: Rc<str>,
    pub parameters: Vec<Parameter>,
    pub returns: Option<(Ty, bool)>,
    pub script: Rc<str>,
}
pub struct Function {
    pub signature: Rc<Signature>,
    pub code: Rc<Code>,
}
impl std::ops::Deref for Function {
    type Target = Signature;
    fn deref(&self) -> &Signature {
        &self.signature
    }
}
pub struct Trigger {
    pub def: &'static EventDef,
    pub call: Call,
    pub code: Rc<Code>,
}
/// A part of what comes after the name of a command.
#[derive(Debug)]
pub enum Arg {
    Word(String),
    /// Number of the argument, type, name for a local variable, what the user sees.
    Value { at: usize, ty: Ty, many: bool, type_name: String, name: Option<String> },
    Optional(Vec<Arg>),
    Choice(Vec<Vec<Arg>>),
}
pub struct Command {
    pub name: String,
    pub aliases: Vec<String>,
    pub description: String,
    pub args: Vec<Arg>,
    pub defaults: Vec<Option<Rc<Expr>>>,
    pub usage: Vec<Part>,
    pub permission: Option<String>,
    pub permission_message: Option<Vec<Part>>,
    pub players: bool,
    pub console: bool,
    /// Milliseconds.
    pub cooldown: Option<i64>,
    pub cooldown_message: Option<Vec<Part>>,
    pub cooldown_bypass: Option<String>,
    pub code: Rc<Code>,
    used: RefCell<HashMap<String, i64>>,
}
#[derive(Default)]
pub struct Script {
    pub name: Rc<str>,
    pub triggers: Vec<Rc<Trigger>>,
    pub commands: Vec<Rc<Command>>,
    pub functions: Vec<Rc<Function>>,
    defaults: Vec<Default_>,
    pub problems: Vec<Problem>,
}
/// `{money::%player%} = 100`: used where such a variable isn't set.
struct Default_ {
    /// `None` fits anything without `::`.
    parts: Vec<Option<String>>,
    value: Value,
}

thread_local! {
    static SCRIPTS: RefCell<Vec<Rc<Script>>> = const { RefCell::new(vec![]) };
    static FUNCTIONS: RefCell<HashMap<String, Rc<Function>>> = RefCell::default();
    /// Functions of files that are being loaded.
    static SIGNATURES: RefCell<HashMap<String, Rc<Signature>>> = RefCell::default();
}
pub fn scripts() -> Vec<Rc<Script>> {
    SCRIPTS.with_borrow(Clone::clone)
}
pub fn function(name: &str) -> Option<Rc<Function>> {
    FUNCTIONS.with_borrow(|f| f.get(&name.to_lowercase()).cloned())
}
fn signature(name: &str) -> Option<Rc<Signature>> {
    let name = name.to_lowercase();
    SIGNATURES.with_borrow(|s| s.get(&name).cloned()).or_else(|| function(&name).map(|f| f.signature.clone()))
}
pub fn function_names() -> Vec<String> {
    let mut n: Vec<String> = FUNCTIONS.with_borrow(|f| f.values().map(|f| f.name.to_string()).collect());
    n.extend(SIGNATURES.with_borrow(|f| f.values().map(|f| f.name.to_string()).collect::<Vec<_>>()));
    n
}
/// What a `variables:` section says about a variable that isn't set.
pub fn default_variable(name: &str) -> Option<Value> {
    fn fits(parts: &[Option<String>], name: &str) -> bool {
        match parts {
            [] => name.is_empty(),
            [Some(t), rest @ ..] => name.strip_prefix(t.as_str()).is_some_and(|n| fits(rest, n)),
            [None, rest @ ..] => {
                let end = name.find("::").unwrap_or(name.len());
                (1..=end).rev().filter(|i| name.is_char_boundary(*i)).any(|i| fits(rest, &name[i..]))
            }
        }
    }
    SCRIPTS.with_borrow(|s| s.iter().flat_map(|s| &s.defaults).find(|d| d.parts.len() > 1 && fits(&d.parts, name)).map(|d| d.value.clone()))
}

/// Reads `a: number, b: text = "x"`.
fn parameters(s: &str, p: &mut Parser) -> Result<Vec<Parameter>, String> {
    let mut out: Vec<Parameter> = vec![];
    let mut rest = s.trim();
    while !rest.is_empty() {
        // up to the next comma outside of quotes and brackets
        let (mut depth, mut end) = (0, rest.len());
        let mut quoted = false;
        for (i, c) in rest.char_indices() {
            match c {
                '"' => quoted = !quoted,
                '(' | '{' if !quoted => depth += 1,
                ')' | '}' if !quoted => depth -= 1,
                ',' if !quoted && depth == 0 => {
                    end = i;
                    break;
                }
                _ => {}
            }
        }
        let one = rest[..end].trim();
        rest = rest.get(end + 1..).unwrap_or("").trim();
        let (name, ty) = one.split_once(':').ok_or_else(|| format!("\"{one}\" needs a type, as in \"{one}: number\""))?;
        let (ty, default) = match ty.split_once('=') {
            Some((t, d)) => (t, Some(d.trim())),
            None => (ty, None),
        };
        let mut ty = ty.trim().to_lowercase();
        let optional = ty.starts_with("optional ") || ty.starts_with('[');
        ty = ty.trim_start_matches("optional ").trim_matches(['[', ']']).trim().to_owned();
        let (ty, many) = types::by_name(&ty).ok_or_else(|| format!("I don't know the type \"{ty}\"; types are number, text, player, item, location and so on"))?;
        let default = match default {
            Some(d) => Some(p.expr(d, ty).ok_or_else(|| format!("I don't understand the value \"{d}\""))?),
            None => None,
        };
        let name = name.trim().to_lowercase();
        if name.is_empty() || out.iter().any(|o| o.name == name) {
            return Err(format!("the name \"{name}\" is empty or there twice"));
        }
        out.push(Parameter { name, ty, many, optional, default });
    }
    Ok(out)
}
pub fn signature_of(f: &FunctionDef) -> Result<Signature, String> {
    let mut p = Parser::new(&|_| None);
    p.start(0);
    Ok(Signature { name: f.name.into(), parameters: parameters(f.parameters, &mut p)?, returns: Some((f.ty, f.many)), script: "".into() })
}

/// Reads `<player> [<number=5>] [on|off]`.
fn command_args(s: &str, p: &mut Parser) -> Result<(Vec<Arg>, Vec<Option<Rc<Expr>>>), String> {
    struct Reader<'a, 'b, 'c> {
        rest: &'a str,
        defaults: Vec<Option<Rc<Expr>>>,
        parser: &'b mut Parser<'c>,
        depth: u32,
    }
    impl Reader<'_, '_, '_> {
        fn sequence(&mut self) -> Result<Vec<Arg>, String> {
            let mut out = vec![];
            let mut word = String::new();
            self.depth += 1;
            if self.depth > 10 {
                return Err("too many brackets".into());
            }
            while let Some(c) = self.rest.chars().next() {
                if "|])".contains(c) {
                    break;
                }
                self.rest = &self.rest[c.len_utf8()..];
                if " <[(".contains(c) && !word.is_empty() {
                    out.push(Arg::Word(std::mem::take(&mut word).to_lowercase()));
                }
                match c {
                    ' ' => {}
                    '<' => {
                        let (inner, rest) = self.rest.split_once('>').ok_or("a > is missing")?;
                        self.rest = rest;
                        out.push(self.value(inner)?);
                    }
                    '[' | '(' => {
                        let mut all = vec![self.sequence()?];
                        while let Some(r) = self.rest.strip_prefix('|') {
                            self.rest = r;
                            all.push(self.sequence()?);
                        }
                        let close = if c == '[' { ']' } else { ')' };
                        self.rest = self.rest.strip_prefix(close).ok_or_else(|| format!("a {close} is missing"))?;
                        let one = if all.len() == 1 { all.remove(0) } else { vec![Arg::Choice(all)] };
                        if c == '[' { out.push(Arg::Optional(one)) } else { out.extend(one) }
                    }
                    c => word.push(c),
                }
            }
            if !word.is_empty() {
                out.push(Arg::Word(word.to_lowercase()));
            }
            self.depth -= 1;
            Ok(out)
        }
        fn value(&mut self, s: &str) -> Result<Arg, String> {
            let (s, default) = match s.split_once('=') {
                Some((s, d)) => (s, Some(d.trim())),
                None => (s, None),
            };
            let (name, type_name) = match s.split_once(':') {
                Some((n, t)) if !n.trim().is_empty() => (Some(n.trim().to_lowercase()), t.trim()),
                Some((_, t)) => (None, t.trim()),
                None => (None, s.trim()),
            };
            let type_name = type_name.trim_start_matches('-').to_lowercase();
            let (ty, many) = types::by_name(&type_name)
                .ok_or_else(|| format!("I don't know the type \"{type_name}\" of an argument; types are text, number, integer, player, item, time span and so on"))?;
            let default = match default {
                None => None,
                Some(d) => {
                    let inner = d.strip_prefix('%').and_then(|d| d.strip_suffix('%')).unwrap_or(d);
                    let e = self.parser.expr(inner, ty).or_else(|| (ty == types::TEXT).then(|| self.parser.text(inner).map(|t| Rc::new(Expr::Text(t)))).flatten());
                    Some(e.ok_or_else(|| format!("I don't understand the default value \"{d}\""))?)
                }
            };
            self.defaults.push(default);
            Ok(Arg::Value { at: self.defaults.len() - 1, ty, many, type_name, name })
        }
    }
    let mut r = Reader { rest: s, defaults: vec![], parser: p, depth: 0 };
    let args = r.sequence()?;
    if !r.rest.is_empty() {
        return Err(format!("a bracket is alone near \"{}\"", r.rest));
    }
    Ok((args, r.defaults))
}
/// Shows arguments the way `/help` does.
fn usage(args: &[Arg], out: &mut String) {
    for a in args {
        if !out.is_empty() && !out.ends_with([' ', '[', '(', '|']) {
            out.push(' ');
        }
        match a {
            Arg::Word(w) => *out += w,
            Arg::Value { type_name, name, .. } => *out += &format!("<{}>", name.as_ref().unwrap_or(type_name)),
            Arg::Optional(all) => {
                let mut inner = String::new();
                usage(all, &mut inner);
                *out += &format!("[{inner}]");
            }
            Arg::Choice(all) => {
                let all: Vec<String> = all
                    .iter()
                    .map(|a| {
                        let mut inner = String::new();
                        usage(a, &mut inner);
                        inner
                    })
                    .collect();
                *out += &all.join("|");
            }
        }
    }
}

/// What a player typed for one argument.
fn arg_value(words: &[&str], ty: Ty, many: bool, type_name: &str) -> Result<Vals, String> {
    let text = words.join(" ");
    if many {
        let mut out = Vals::new();
        for part in text.split(',').flat_map(|p| p.split(" and ")) {
            let w: Vec<&str> = part.split_whitespace().collect();
            out.extend(arg_value(&w, ty, false, type_name.trim_end_matches('s'))?);
        }
        return Ok(out);
    }
    let one = |v: Value| Ok(Vals::from_iter([v]));
    if ty == types::PLAYER || ty == types::SENDER {
        let id = value::player_from_uuid(&text);
        let online = if words.len() == 1 { crate::server::find_player(&text) } else { None };
        let offline = || if type_name.contains("offline") { id.or_else(|| value::known_player(&text)) } else { None };
        return match online.or_else(offline) {
            Some(p) => one(p.into()),
            None if type_name.contains("offline") => Err(format!("The player {text} was never here")),
            None => Err(format!("There is no player called {text} online")),
        };
    }
    if ty.has(types::TEXT) {
        let t = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(&text);
        return one(t.into());
    }
    if ty == types::WORLD {
        return value::world(&text).map_or_else(|| Err(format!("There is no world called {text}")), |w| one(w.into()));
    }
    match crate::parse::literal(&text, ty) {
        Some(Value::Num(n)) if n.fract() != 0.0 && type_name.starts_with(['i', 'l']) => Err(format!("{text} isn't a whole number")),
        Some(v) => one(v),
        None => Err(format!("\"{text}\" isn't {} {type_name}", if type_name.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" })),
    }
}
impl Command {
    /// Fits what was typed to the arguments. The error is for the player; without text it is the usage.
    pub fn read(&self, typed: &str) -> Result<Vec<Option<Vals>>, Option<String>> {
        struct Reader<'a> {
            words: Vec<&'a str>,
            /// The mistake that was furthest to the right.
            mistake: Option<(usize, String)>,
            steps: u32,
        }
        type Next<'n> = &'n mut dyn FnMut(&mut Reader, usize, &mut Vec<Option<Vals>>) -> bool;
        impl Reader<'_> {
            fn go(&mut self, args: &[Arg], at: usize, out: &mut Vec<Option<Vals>>, next: Next) -> bool {
                self.steps += 1;
                if self.steps > 3000 {
                    return false;
                }
                let Some((first, rest)) = args.split_first() else { return next(self, at, out) };
                match first {
                    Arg::Word(w) => self.words.get(at).is_some_and(|x| x.eq_ignore_ascii_case(w)) && self.go(rest, at + 1, out, next),
                    Arg::Optional(inner) => {
                        self.go(inner, at, out, &mut |r, at, out| r.go(rest, at, out, next)) || self.go(rest, at, out, next)
                    }
                    Arg::Choice(all) => all.iter().any(|a| self.go(a, at, out, &mut |r, at, out| r.go(rest, at, out, next))),
                    Arg::Value { at: n, ty, many, type_name, .. } => {
                        // text takes as much as it can
                        let longest = self.words.len().saturating_sub(at);
                        let mut lengths: Vec<usize> = (1..=longest).collect();
                        if ty.has(types::TEXT) && rest.is_empty() {
                            lengths.reverse();
                        }
                        for l in lengths {
                            match arg_value(&self.words[at..at + l], *ty, *many, type_name) {
                                Ok(v) => {
                                    let old = out[*n].replace(v);
                                    if self.go(rest, at + l, out, next) {
                                        return true;
                                    }
                                    out[*n] = old;
                                }
                                Err(e) => {
                                    if l == 1 && self.mistake.as_ref().is_none_or(|m| at >= m.0) {
                                        self.mistake = Some((at, e));
                                    }
                                }
                            }
                        }
                        false
                    }
                }
            }
        }
        let words: Vec<&str> = typed.split_whitespace().collect();
        let count = words.len();
        let mut out = vec![None; self.defaults.len()];
        let mut r = Reader { words, mistake: None, steps: 0 };
        if r.go(&self.args, 0, &mut out, &mut |_, at, _| at == count) { Ok(out) } else { Err(r.mistake.map(|m| m.1)) }
    }
    fn message(&self, parts: &[Part], event: &Rc<Event>) -> String {
        crate::text::out(&Run::new(&self.code, event.clone()).text(parts))
    }
    /// Someone typed the command. Gives an answer if something was wrong.
    pub fn run(&self, player: Option<gourd_plugin::Player>, typed: &str, label: &str) -> Option<String> {
        let who = player.map_or(Value::Console, Value::Player);
        let mut event = Event::new(Table::all().command?).with("sender", who).with("player", player).with("command", format!("{label} {typed}").trim());
        event = event.with("label", label);
        if let Some(p) = &self.permission {
            if player.is_some_and(|x| !crate::server::may(x, p)) {
                let event = Rc::new(event);
                return Some(self.permission_message.as_ref().map_or_else(|| "&cYou don't have permission to use this command.".into(), |m| self.message(m, &event)));
            }
        }
        if player.is_some() && !self.players {
            return Some("&cOnly the console can use this command.".into());
        }
        if player.is_none() && !self.console {
            return Some("&cOnly players can use this command.".into());
        }
        let args = match self.read(typed) {
            Ok(a) => a,
            Err(e) => {
                let event = Rc::new(event);
                let mut out = e.map(|e| format!("&c{e}\n")).unwrap_or_default();
                out += &format!("&cHow to use it: &r{}", self.message(&self.usage, &event));
                return Some(out);
            }
        };
        // the first event has no arguments yet; defaults may ask for the player
        let first = Rc::new(event);
        let mut run = Run::new(&self.code, first.clone());
        let args: Vec<Vals> = args.into_iter().zip(&self.defaults).map(|(a, d)| a.or_else(|| d.as_ref().map(|d| run.eval(d))).unwrap_or_default()).collect();
        let event = Event { def: first.def, vals: first.vals.clone(), cancelled: Cell::new(false), args };
        if let (Some(cooldown), Some(p)) = (self.cooldown, player) {
            let key = value::entity_uuid(p.into());
            let now = crate::host::unix_ms();
            let passed = self.used.borrow().get(&key).map(|t| now - t);
            let free = self.cooldown_bypass.as_ref().is_some_and(|b| crate::server::may(p, b));
            if let Some(passed) = passed.filter(|t| *t < cooldown && !free) {
                let event = Rc::new(event.with("remaining time", Value::Span(cooldown - passed)).with("elapsed time", Value::Span(passed)).with("cooldown time", Value::Span(cooldown)));
                let left = value::span_text(((cooldown - passed) / 1000).max(1) * 1000);
                return Some(self.cooldown_message.as_ref().map_or_else(|| format!("&cPlease wait {left} before you use this command again."), |m| self.message(m, &event)));
            }
            self.used.borrow_mut().insert(key, now);
        }
        let event = Rc::new(event);
        let mut run = Run::new(&self.code, event.clone());
        fn locals(args: &[Arg], event: &Event, run: &mut Run) {
            for a in args {
                match a {
                    Arg::Value { at, many, name: Some(name), .. } => {
                        let v = event.args[*at].clone();
                        if *many { run.locals.add(name, v) } else { run.locals.set(name, v.into_iter().next()) }
                    }
                    Arg::Optional(a) => locals(a, event, run),
                    Arg::Choice(all) => all.iter().for_each(|a| locals(a, event, run)),
                    _ => {}
                }
            }
        }
        locals(&self.args, &event, &mut run);
        run.go();
        None
    }
}

/// Lets a player use the command again at once.
pub fn cancel_cooldown(command: &str, p: gourd_plugin::Player) {
    let key = value::entity_uuid(p.into());
    for c in scripts().iter().flat_map(|s| s.commands.iter()).filter(|c| c.name == command) {
        c.used.borrow_mut().remove(&key);
    }
}

/// `key: value` lines and sections of a command.
fn entry(n: &Node) -> (String, Option<&str>) {
    if n.section {
        return (n.text.to_lowercase(), None);
    }
    match n.text.split_once(':') {
        Some((k, v)) => (k.trim().to_lowercase(), Some(v.trim())),
        None => (n.text.to_lowercase(), None),
    }
}
fn unquote(s: &str) -> &str {
    if s.len() > 1 && crate::pattern::string_end(s, 0) == Some(s.len()) && s.starts_with('"') { &s[1..s.len() - 1] } else { s }
}

/// A file while it is read. This can be done in parts, because a big one takes a while.
pub struct Loading {
    script: Script,
    nodes: std::vec::IntoIter<Node>,
}
impl Loading {
    /// Reads the structure, the options and the first lines of functions.
    pub fn new(name: &str, source: &str) -> Self {
        let mut problems = vec![];
        let mut nodes = nodes(source, &mut problems);
        let mut options = HashMap::new();
        for n in nodes.iter().filter(|n| n.section && n.text.eq_ignore_ascii_case("options")) {
            fn collect(n: &Node, prefix: &str, options: &mut HashMap<String, String>, problems: &mut Vec<Problem>) {
                for c in &n.children {
                    let (k, v) = entry(c);
                    match v {
                        Some(v) => drop(options.insert(format!("{prefix}{k}"), v.to_owned())),
                        None if !c.children.is_empty() => collect(c, &format!("{prefix}{k}."), options, problems),
                        None if c.section => drop(options.insert(format!("{prefix}{k}"), String::new())),
                        None => problems.push(Problem { line: c.line, text: "an option looks like \"name: value\"".into(), hint: None, warning: false }),
                    }
                }
            }
            collect(n, "", &mut options, &mut problems);
        }
        nodes.retain(|n| !n.text.eq_ignore_ascii_case("options"));
        fn put(n: &mut Node, options: &HashMap<String, String>, problems: &mut Vec<Problem>) {
            if n.text.contains("{@") {
                match put_options(&n.text, options) {
                    Ok(t) => n.text = t,
                    Err(o) => {
                        let near = options.keys().map(|k| (names::distance(k, &o), k)).min().filter(|d| d.0 <= 2).map(|d| format!("did you mean {{@{}}}?", d.1));
                        problems.push(Problem {
                            line: n.line,
                            text: format!("there is no option called \"{o}\""),
                            hint: near.or(Some("options are in the \"options:\" section at the top of the file".into())),
                            warning: false,
                        });
                    }
                }
            }
            n.children.iter_mut().for_each(|c| put(c, options, problems));
        }
        nodes.iter_mut().for_each(|n| put(n, &options, &mut problems));
        let name: Rc<str> = name.into();
        for n in nodes.iter().filter(|n| n.section) {
            if let Some(line) = function_line(&n.text) {
                let mut p = Parser::new(&signature);
                p.start(n.line);
                match function_signature(line, &name, &mut p) {
                    Ok(s) => {
                        let key = s.name.to_lowercase();
                        let other = signature(&key).filter(|o| o.script != name || SIGNATURES.with_borrow(|x| x.contains_key(&key)));
                        if let Some(o) = other {
                            p.problem(format!("there is already a function {}() in {}", s.name, o.script), Some("give it another name".into()));
                        } else {
                            SIGNATURES.with_borrow_mut(|x| x.insert(key, Rc::new(s)));
                        }
                    }
                    Err(e) => p.problem(e, Some("a function starts like this: function name(player: player, amount: number = 1) :: number:".into())),
                }
                problems.extend(p.problems);
            }
        }
        Self { script: Script { name, problems, ..Script::default() }, nodes: nodes.into_iter() }
    }
    /// Reads the next event, command or function. False at the end.
    pub fn step(&mut self) -> bool {
        let Some(n) = self.nodes.next() else { return false };
        let mut p = Parser::new(&signature);
        p.start(n.line);
        structure(&n, &mut p, &mut self.script);
        self.script.problems.append(&mut p.problems);
        true
    }
    /// It is complete; from now on it is used.
    pub fn finish(mut self) -> Rc<Script> {
        self.script.problems.sort_by_key(|p| p.line);
        // the same mistake can be found twice
        self.script.problems.sort_by_key(|p| p.line);
        self.script.problems.dedup();
        let s = Rc::new(self.script);
        FUNCTIONS.with_borrow_mut(|all| {
            for f in &s.functions {
                all.insert(f.name.to_lowercase(), f.clone());
            }
        });
        SIGNATURES.with_borrow_mut(|all| all.retain(|_, x| x.script != s.name));
        for d in s.defaults.iter().filter(|d| d.parts.len() == 1) {
            let name = d.parts[0].clone().unwrap_or_default();
            VARS.with_borrow_mut(|v| {
                if v.get(&name).is_none() {
                    v.set(&name, Some(d.value.clone()));
                }
            });
        }
        SCRIPTS.with_borrow_mut(|all| all.push(s.clone()));
        s
    }
}
/// Takes a script out of use.
pub fn unload(name: &str) -> Option<Rc<Script>> {
    let s = SCRIPTS.with_borrow_mut(|all| {
        let i = all.iter().position(|s| &*s.name == name)?;
        Some(all.remove(i))
    })?;
    let codes = s.triggers.iter().map(|t| &t.code).chain(s.commands.iter().map(|c| &c.code)).chain(s.functions.iter().map(|f| &f.code));
    codes.for_each(|c| c.gone.set(true));
    FUNCTIONS.with_borrow_mut(|f| f.retain(|_, f| f.script != s.name));
    crate::run::forget_waiting();
    Some(s)
}

fn function_line(s: &str) -> Option<&str> {
    let low = s.to_lowercase();
    ["function ", "local function ", "global function "].iter().find(|p| low.starts_with(**p)).map(|p| s[p.len()..].trim())
}
fn function_signature(s: &str, script: &Rc<str>, p: &mut Parser) -> Result<Signature, String> {
    let (name, rest) = s.split_once('(').ok_or("the ( after the name of the function is missing")?;
    let (params, after) = rest.rsplit_once(')').ok_or("the ) after the arguments is missing")?;
    let name = name.trim();
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return Err(format!("\"{name}\" can't be the name of a function; use letters, digits and _"));
    }
    if Table::all().functions.iter().any(|f| f.name.eq_ignore_ascii_case(name)) {
        return Err(format!("{name}() is already there without a script; use another name"));
    }
    let after = after.trim();
    let ty = after.strip_prefix("::").or(after.strip_prefix("->")).or(after.strip_prefix("returns ")).map(str::trim);
    let returns = match ty {
        None if after.is_empty() => None,
        Some(t) => Some(types::by_name(&t.to_lowercase()).ok_or_else(|| format!("I don't know the type \"{t}\""))?),
        None => return Err(format!("I don't understand \"{after}\" after the function")),
    };
    Ok(Signature { name: name.into(), parameters: parameters(params, p)?, returns, script: script.clone() })
}

fn code(p: &mut Parser, nodes: &[Node], script: &Script, what: &str) -> Rc<Code> {
    let mut ops = vec![];
    let fails = p.block(nodes, &mut ops);
    let end = ops.len();
    for f in fails {
        if let crate::run::Op::Unless(_, to) = &mut ops[f].0 {
            *to = end;
        }
    }
    Rc::new(Code { ops, script: script.name.clone(), what: what.into(), too_long: Cell::new(0), gone: Cell::new(false) })
}

fn structure(n: &Node, p: &mut Parser, script: &mut Script) {
    let low = n.text.to_lowercase();
    if !n.section {
        if low.starts_with("using ") || low.starts_with("import ") || low == "auto reload" {
            return;
        }
        let hint = if low.starts_with("on ") || low.starts_with("command ") || low.starts_with("function ") {
            "put a : at the end of this line"
        } else {
            "events, commands and functions start at the left and end with a colon; everything they do is indented below"
        };
        return p.problem(format!("this line is alone: {}", n.text), Some(hint.into()));
    }
    if low == "variables" {
        return variables(n, p, script);
    }
    if low == "aliases" {
        for c in &n.children {
            p.start(c.line);
            match c.text.split_once('=') {
                Some((k, v)) if names::add_alias(k.trim(), v.trim()) => {}
                _ => p.problem("an alias looks like \"name = item, item\"", None),
            }
        }
        return;
    }
    if low.starts_with("command ") {
        return command(n, p, script);
    }
    if let Some(line) = function_line(&n.text) {
        let name = line.split('(').next().unwrap_or("").trim().to_lowercase();
        // its first line was read before
        let Some(s) = signature(&name).filter(|s| s.script == script.name) else { return };
        if script.functions.iter().any(|f| f.name == s.name) {
            return;
        }
        p.returns = Some(s.returns);
        p.event = Table::all().in_function;
        let code = code(p, &n.children, script, &format!("function {}", s.name));
        script.functions.push(Rc::new(Function { signature: s, code }));
        return;
    }
    if ["auto reload", "usage", "description"].contains(&&*low) {
        return;
    }
    if n.children.is_empty() {
        p.warn("nothing is below this line");
    }
    for (def, call) in p.event_line(&n.text) {
        p.event = Some(def);
        let what = if low.starts_with("on ") || def.source == Source::Every || def.source == Source::At { n.text.clone() } else { format!("on {}", n.text) };
        let code = code(p, &n.children, script, &what);
        script.triggers.push(Rc::new(Trigger { def, call, code }));
    }
}

fn variables(n: &Node, p: &mut Parser, script: &mut Script) {
    for c in &n.children {
        p.start(c.line);
        let Some((name, value)) = c.text.split_once('=') else {
            p.problem("this looks like \"{name} = value\"", None);
            continue;
        };
        let name = name.trim();
        let name = name.strip_prefix('{').and_then(|n| n.strip_suffix('}')).unwrap_or(name).to_lowercase();
        if name.starts_with('_') {
            p.problem("local variables, which start with _, can't have a value here", Some("they are empty when an event starts".into()));
            continue;
        }
        if name.ends_with('*') || name.contains("<none>") {
            p.problem("only single variables can be here, not whole lists", None);
            continue;
        }
        let Some(e) = p.expr(value, types::ANY) else {
            p.problem(format!("I don't understand the value \"{}\"", value.trim()), Some("texts need quotes".into()));
            continue;
        };
        let event = Rc::new(Event::new(Table::all().in_function.expect("the table has it")));
        let code = Rc::new(Code { ops: vec![], script: script.name.clone(), what: "variables".into(), too_long: Cell::new(0), gone: Cell::new(false) });
        let Some(value) = Run::new(&code, event).one(&e) else { continue };
        let parts = name.split('%').enumerate().filter(|(i, t)| i % 2 == 1 || !t.is_empty()).map(|(i, t)| (i % 2 == 0).then(|| t.to_owned())).collect();
        script.defaults.push(Default_ { parts, value });
    }
}

fn command(n: &Node, p: &mut Parser, script: &mut Script) {
    let line = n.text[8..].trim().trim_start_matches('/');
    let (name, rest) = line.split_once([' ', '<', '[']).map_or((line, ""), |(n, _)| (n, line[n.len()..].trim()));
    let name = name.to_lowercase();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c)) {
        return p.problem(format!("/{name} can't be the name of a command"), Some("use letters from a to z, digits, _ and -".into()));
    }
    if script.commands.iter().any(|c| c.name == name) || scripts().iter().any(|s| s.name != script.name && s.commands.iter().any(|c| c.name == name)) {
        return p.problem(format!("there is already a command /{name} in a script"), None);
    }
    p.event = Table::all().command;
    let (args, defaults) = match command_args(rest, p) {
        Ok(a) => a,
        Err(e) => return p.problem(e, Some("a command starts like this: command /pay <player> <number> [<text>]:".into())),
    };
    fn infos(args: &[Arg], out: &mut Vec<ArgInfo>) {
        for a in args {
            match a {
                Arg::Value { ty, many, .. } => out.push(ArgInfo { ty: *ty, many: *many }),
                Arg::Optional(a) => infos(a, out),
                Arg::Choice(all) => all.iter().for_each(|a| infos(a, out)),
                Arg::Word(_) => {}
            }
        }
    }
    infos(&args, &mut p.args);
    let mut shown = format!("/{name}");
    usage(&args, &mut shown);
    let mut c = Command {
        name: name.clone(),
        aliases: vec![],
        description: String::new(),
        args,
        defaults,
        usage: vec![Part::Text(shown.into())],
        permission: None,
        permission_message: None,
        players: true,
        console: true,
        cooldown: None,
        cooldown_message: None,
        cooldown_bypass: None,
        code: Rc::new(Code { ops: vec![], script: script.name.clone(), what: "".into(), too_long: Cell::new(0), gone: Cell::new(false) }),
        used: RefCell::default(),
    };
    const ENTRIES: [&str; 12] = [
        "trigger", "permission", "permission message", "description", "usage", "aliases", "executable by", "cooldown", "cooldown message", "cooldown bypass",
        "cooldown storage", "prefix",
    ];
    let mut trigger = false;
    for e in &n.children {
        p.start(e.line);
        let (key, v) = entry(e);
        let text = unquote(v.unwrap_or(""));
        match (key.as_str(), v) {
            ("trigger", None) => {
                trigger = true;
                c.code = code(p, &e.children, script, &format!("command /{name}"));
            }
            ("permission", Some(_)) => c.permission = Some(text.to_owned()).filter(|t| !t.is_empty()),
            ("permission message", Some(_)) => c.permission_message = p.text(text),
            ("description", Some(_)) => c.description = crate::text::uncolored(&crate::text::format(text)),
            ("usage", Some(_)) => c.usage = p.text(text).unwrap_or_default(),
            ("aliases" | "alias", Some(_)) => {
                let list = text.split([',', ' ']).map(|a| a.trim().trim_start_matches('/').to_lowercase());
                c.aliases = list.filter(|a| !a.is_empty() && a.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))).collect();
            }
            ("executable by", Some(_)) => {
                let t = text.to_lowercase();
                (c.players, c.console) = (t.contains("player"), t.contains("console"));
                if !c.players && !c.console {
                    p.problem("this can be \"players\", \"console\" or \"players and console\"", None);
                }
            }
            ("cooldown", Some(_)) => match value::parse_span(text) {
                Some(s) => c.cooldown = Some(s),
                None => p.problem(format!("\"{text}\" isn't a time"), Some("write it like \"cooldown: 30 seconds\"".into())),
            },
            ("cooldown message", Some(_)) => c.cooldown_message = p.text(text),
            ("cooldown bypass", Some(_)) => c.cooldown_bypass = Some(text.to_owned()),
            ("cooldown storage" | "prefix", Some(_)) => {}
            _ => {
                let near = ENTRIES.iter().map(|k| (names::distance(k, &key), *k)).min().filter(|d| d.0 <= 3 && d.0 > 0);
                let hint = near.map_or_else(|| format!("commands can have: {}; the code goes below \"trigger:\"", ENTRIES.join(", ")), |d| format!("did you mean \"{}:\"?", d.1));
                p.problem(format!("a command can't have \"{key}\""), Some(hint));
            }
        }
    }
    if !trigger {
        p.start(n.line);
        return p.problem("this command does nothing", Some("add \"trigger:\" below it, and the code below that".into()));
    }
    script.commands.push(Rc::new(c));
}

#[cfg(test)]
impl Script {
    /// Everything that the lines were understood as.
    pub fn understood(&self) -> String {
        let codes = self.triggers.iter().map(|t| &t.code).chain(self.commands.iter().map(|c| &c.code)).chain(self.functions.iter().map(|f| &f.code));
        let calls: Vec<_> = self.triggers.iter().map(|t| (t.def, &t.call)).collect();
        format!("{calls:?} {:?}", codes.map(|c| &c.ops).collect::<Vec<_>>())
    }
}
#[cfg(test)]
pub fn load_for_tests(name: &str, source: &str) -> Rc<Script> {
    names::load_for_tests();
    unload(name);
    let mut l = Loading::new(name, source);
    while l.step() {}
    l.finish()
}
