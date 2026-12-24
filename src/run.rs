//! Runs scripts that were parsed.
use crate::host;
use crate::syntax::{ConditionDef, EffectDef, EventDef, ExpressionDef, FunctionDef, Mode, Row};
use crate::text;
use crate::types::{self, Ty};
use crate::value::{self, Inv, ItemValue, Vals, Value};
use crate::vars::Vars;
use gourd_plugin::{BlockPos, Entity, Location, Player, Pos, World};
use smallvec::smallvec;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// Something that gives values.
#[derive(Debug)]
pub enum Expr {
    /// Something written out. With several meanings the first is the most likely.
    Lit(Vec<Value>),
    /// Joined with `and`, or with `or` if true.
    List(Vec<Rc<Expr>>, bool),
    Text(Vec<Part>),
    Var(Var),
    Call(&'static ExpressionDef, Call),
    /// Something the event knows.
    Event(&'static str, Ty, bool),
    /// Of the loop with this number, the outermost is 0.
    Loop(usize, Looped, Ty),
    /// An argument of the command, from 0.
    Arg(usize, Ty, bool),
    /// All arguments.
    Args(Ty),
    Function(Rc<str>, Vec<Option<Rc<Expr>>>, Ty, bool),
    BuiltIn(&'static FunctionDef, Vec<Option<Rc<Expr>>>),
    Math(char, Rc<Expr>, Rc<Expr>),
    /// `a if c else b`
    Choose(Box<Cond>, Rc<Expr>, Rc<Expr>),
    /// `a ? b`: b if a isn't set.
    Else(Rc<Expr>, Rc<Expr>),
    Test(Box<Cond>),
    /// `{list::*} where [input is 5]`
    Where(Rc<Expr>, Box<Cond>),
    /// The value a `where` looks at.
    Input,
    /// Where that value is in its list.
    InputIndex,
    /// `{list::*} transformed using [input + 1]`
    Map(Rc<Expr>, Rc<Expr>),
    /// `{list::*} reduced with [reduced value + input]`
    Reduce(Rc<Expr>, Rc<Expr>),
    /// What a `reduced with` has so far.
    Reduced,
    /// What the last effect of a kind made.
    Last(&'static str),
    /// Turned into this type.
    As(Rc<Expr>, Ty, bool),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Looped {
    Value,
    Index,
    Count,
    Previous,
    Next,
}
#[derive(Debug)]
pub enum Part {
    Text(Rc<str>),
    Expr(Rc<Expr>),
    /// Inside a string of the JSON for clickable text.
    Quoted(Rc<Expr>),
}
#[derive(Debug)]
pub struct Var {
    pub name: Vec<Part>,
    pub local: bool,
    /// Ends with `::*`.
    pub list: bool,
}
/// A row of the table with what stands in its slots.
#[derive(Debug, Default)]
pub struct Call {
    pub args: Vec<Option<Rc<Expr>>>,
    pub tags: Vec<&'static str>,
    pub texts: Vec<Rc<str>>,
    pub pattern: usize,
}
#[derive(Debug)]
pub enum Cond {
    Call(&'static ConditionDef, Call),
    All(Vec<Cond>),
    Any(Vec<Cond>),
    Not(Box<Cond>),
    Value(Rc<Expr>),
}

/// One step. Numbers are places in the list of steps.
#[derive(Debug)]
pub enum Op {
    Effect(&'static EffectDef, Call),
    Change(Mode, Rc<Expr>, Option<Rc<Expr>>),
    /// Goes on there if it isn't true.
    Unless(Cond, usize),
    Jump(usize),
    /// Starts a loop, or goes there if there is nothing to loop.
    Loop(Rc<Expr>, usize, Option<Rc<Var>>, Option<Rc<Var>>),
    Times(Rc<Expr>, usize),
    /// Takes the next value and goes back to that place, or leaves the loop.
    Next(usize, Option<Rc<Var>>, Option<Rc<Var>>),
    /// Forgets that many loops.
    Leave(usize),
    Wait(Rc<Expr>),
    /// Runs what comes next after this time, and goes on at that place at once.
    Later(Rc<Expr>, usize),
    /// Every value of a list becomes something else.
    Transform(Rc<Expr>, Rc<Expr>),
    /// Only values that fit stay in a list.
    Filter(Rc<Expr>, Cond),
    /// Sorts a list by something, the biggest first if true.
    Sort(Rc<Expr>, Rc<Expr>, bool),
    /// Checks every tick, until the longest time is over.
    WaitUntil(Cond, Option<Rc<Expr>>, bool),
    Return(Option<Rc<Expr>>),
    Call(Rc<Expr>),
    Stop,
}
pub struct Code {
    pub ops: Vec<(Op, u32)>,
    /// Name of the file.
    pub script: Rc<str>,
    /// For messages: `on join`.
    pub what: Rc<str>,
    /// How often it was stopped because it took too long.
    pub too_long: Cell<u32>,
    /// The script was reloaded or turned off.
    pub gone: Cell<bool>,
}

pub struct Event {
    pub def: &'static EventDef,
    pub vals: RefCell<Vec<(&'static str, Vals)>>,
    pub cancelled: Cell<bool>,
    pub args: Vec<Vals>,
    /// Asks for what is too much work to know in advance, such as drops.
    pub ask: Option<Ask>,
    /// For the arguments with these numbers.
    pub suggestions: RefCell<Vec<(usize, Vec<String>)>>,
}
pub type Ask = Rc<dyn Fn(&str) -> Option<Vals>>;
impl Event {
    pub fn new(def: &'static EventDef) -> Self {
        Self { def, vals: RefCell::default(), cancelled: Cell::new(false), args: vec![], ask: None, suggestions: RefCell::default() }
    }
    pub fn with(self, name: &'static str, v: impl value::IntoVals) -> Self {
        self.vals.borrow_mut().push((name, v.vals()));
        self
    }
    pub fn get(&self, name: &str) -> Vals {
        let known = self.vals.borrow().iter().find(|v| v.0 == name).map(|v| v.1.clone());
        known.or_else(|| self.ask.as_ref()?(name)).unwrap_or_default()
    }
    pub fn one(&self, name: &str) -> Option<Value> {
        self.get(name).into_iter().next()
    }
    pub fn set(&self, name: &'static str, v: Vals) {
        let mut vals = self.vals.borrow_mut();
        match vals.iter_mut().find(|x| x.0 == name) {
            Some(x) => x.1 = v,
            None => vals.push((name, v)),
        }
    }
}

enum Items {
    List(std::vec::IntoIter<(Rc<str>, Value)>),
    Count(u64),
}
struct Loop {
    items: Items,
    index: Rc<str>,
    value: Option<Value>,
    count: u64,
    previous: Option<Value>,
    next: Option<Option<(Rc<str>, Value)>>,
}
impl Loop {
    fn take(&mut self) -> Option<(Rc<str>, Value)> {
        if let Some(n) = self.next.take() {
            return n;
        }
        match &mut self.items {
            Items::List(l) => l.next(),
            Items::Count(0) => None,
            Items::Count(n) => {
                *n -= 1;
                let at = self.count + 1;
                Some((at.to_string().into(), Value::Num(at as f64)))
            }
        }
    }
    fn step(&mut self) -> bool {
        let Some((i, v)) = self.take() else { return false };
        self.previous = self.value.replace(v);
        self.index = i;
        self.count += 1;
        true
    }
}

/// A running script.
pub struct Run {
    pub event: Rc<Event>,
    pub locals: Vars,
    code: Rc<Code>,
    at: usize,
    loops: Vec<Loop>,
    until: Option<u64>,
    result: Vals,
    input: Vec<(Rc<str>, Value)>,
    reduced: Vec<Value>,
}

/// How long all scripts together can run without a break, in milliseconds. After two seconds Gourd would stop the plugin.
const LONGEST: u64 = 700;
/// Memory that scripts can't use up, in bytes: the server allows 128 MB.
const MEMORY: usize = 104 << 20;
const DEEPEST: u32 = 30;
const LONGEST_TEXT: usize = 1 << 20;

thread_local! {
    pub static VARS: RefCell<Vars> = RefCell::new(Vars::saved());
    static WAITING: RefCell<Vec<(u64, u64, Run)>> = const { RefCell::new(vec![]) };
    static TICK: Cell<u64> = const { Cell::new(0) };
    static WAIT_ID: Cell<u64> = const { Cell::new(0) };
    static STARTED: Cell<Option<u64>> = const { Cell::new(None) };
    static STEPS: Cell<u32> = const { Cell::new(0) };
    static TOO_LONG: Cell<bool> = const { Cell::new(false) };
    /// It was already said why.
    static SAID: Cell<bool> = const { Cell::new(false) };
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    static COMPLAINTS: RefCell<HashMap<String, u32>> = RefCell::default();
    /// Results of the last effects: the last spawned mob and so on.
    pub static LAST: RefCell<HashMap<&'static str, Value>> = RefCell::default();
}
pub fn last(what: &'static str) -> Option<Value> {
    LAST.with_borrow(|l| l.get(what).cloned())
}
pub fn set_last(what: &'static str, v: impl Into<Value>) {
    let v = v.into();
    LAST.with_borrow_mut(|l| l.insert(what, v));
}

/// Counts work; once it is too much, everything that runs ends quickly. Call it at the start of whatever the server starts.
pub fn guarded<R>(f: impl FnOnce() -> R) -> R {
    let outer = STARTED.get();
    if outer.is_none() {
        STARTED.set(Some(host::clock()));
        TOO_LONG.set(false);
        SAID.set(false);
    }
    let r = f();
    if outer.is_none() {
        STARTED.set(None);
    }
    r
}
/// Does a bit of work; false if the script must stop.
pub fn work(amount: u32) -> bool {
    if TOO_LONG.get() {
        return false;
    }
    let steps = STEPS.get() + amount;
    if steps < 200 {
        STEPS.set(steps);
        return true;
    }
    STEPS.set(0);
    let late = STARTED.get().is_some_and(|s| host::clock() - s > LONGEST);
    if late || host::memory() > MEMORY {
        TOO_LONG.set(true);
        return false;
    }
    true
}

/// Says the same thing only a few times.
pub fn complain(text: String) {
    let n = COMPLAINTS.with_borrow_mut(|c| {
        if c.len() > 1000 {
            c.clear();
        }
        let n = c.entry(text.clone()).or_default();
        *n += 1;
        *n
    });
    if n <= 5 {
        host::warn(&text);
    }
}
pub fn reset_complaints() {
    COMPLAINTS.with_borrow_mut(|c| c.clear());
}

impl Run {
    /// The file of the running script.
    pub fn script_name(&self) -> Rc<str> {
        self.code.script.clone()
    }
    pub fn new(code: &Rc<Code>, event: Rc<Event>) -> Self {
        Self { event, locals: Vars::default(), code: code.clone(), at: 0, loops: vec![], until: None, result: Vals::new(), input: vec![], reduced: vec![] }
    }
    pub fn place(&self) -> String {
        let line = self.code.ops.get(self.at.saturating_sub(1)).map_or(0, |o| o.1);
        format!("{}, line {line}", self.code.script)
    }
    /// Runs until the end, or until it has to wait. Gives what a function returns.
    pub fn go(mut self) -> Vals {
        if self.code.too_long.get() >= 3 || self.code.gone.get() {
            return Vals::new();
        }
        let code = self.code.clone();
        while let Some((op, _)) = code.ops.get(self.at) {
            self.at += 1;
            if !work(1) {
                self.stopped();
                return Vals::new();
            }
            match op {
                Op::Effect(def, call) => {
                    if let crate::syntax::Effect::Run(f) = &def.effect {
                        f(&mut C { row: &def.row, call, run: &mut self, all: false });
                    }
                }
                Op::Change(mode, target, new) => self.change(*mode, target, new.as_deref()),
                Op::Unless(cond, to) => {
                    if !self.test(cond) {
                        self.at = *to;
                    }
                }
                Op::Jump(to) => self.at = *to,
                Op::Loop(what, end, value, index) => {
                    let items = self.indexed(what);
                    self.start_loop(Items::List(items.into_iter()), *end, value, index);
                }
                Op::Times(n, end) => {
                    let n = self.one(n).and_then(|v| v.num()).unwrap_or(0.0).max(0.0) as u64;
                    self.start_loop(Items::Count(n), *end, &None, &None);
                }
                Op::Next(start, value, index) => {
                    if self.loops.last_mut().is_some_and(Loop::step) {
                        self.at = *start;
                        self.loop_vars(value, index);
                    } else {
                        self.loops.pop();
                    }
                }
                Op::Leave(n) => self.loops.truncate(self.loops.len().saturating_sub(*n)),
                Op::Wait(time) => {
                    let ms = match self.one(time) {
                        Some(Value::Span(s)) => s,
                        _ => 0,
                    };
                    self.sleep((ms as u64 / 50).max(1));
                    return Vals::new();
                }
                Op::Transform(list, new) => {
                    let Expr::Var(var) = &**list else { continue };
                    for v in self.pairs(var) {
                        if let Some(new) = self.with_input(&v, |r| r.one(new)) {
                            self.set_in_list(var, &v.0, new);
                        }
                    }
                }
                Op::Filter(list, cond) => {
                    let Expr::Var(var) = &**list else { continue };
                    for v in self.pairs(var) {
                        if !self.with_input(&v, |r| r.test(cond)) {
                            if let Some(name) = self.var_name(var) {
                                self.vars(var.local, |s| s.set(&format!("{name}::{}", v.0), None));
                            }
                        }
                    }
                }
                Op::Sort(list, by, down) => {
                    let all = self.indexed(list);
                    let mut all: Vec<_> = all.into_iter().map(|v| (self.with_input(&v, |r| r.one(by)), v.1)).collect();
                    // what has no value to sort by comes last
                    all.sort_by(|a, b| match (&a.0, &b.0) {
                        (Some(a), Some(b)) if *down => crate::table::order(b, a),
                        (Some(a), Some(b)) => crate::table::order(a, b),
                        (a, b) => b.is_some().cmp(&a.is_some()),
                    });
                    self.change_to(Mode::Set, list, all.into_iter().map(|v| v.1).collect(), true);
                }
                Op::Later(time, end) => {
                    let ms = if let Some(Value::Span(s)) = self.one(time) { s } else { 0 };
                    self.copy().sleep((ms as u64 / 50).max(1));
                    self.at = *end;
                }
                Op::WaitUntil(cond, longest, while_true) => {
                    if self.test(cond) == *while_true {
                        let now = TICK.get();
                        if self.until.is_none() {
                            let ms = longest.as_ref().and_then(|l| self.one(l)).and_then(|v| if let Value::Span(s) = v { Some(s) } else { None });
                            self.until = Some(ms.map_or(u64::MAX, |ms| now + ms as u64 / 50));
                        }
                        if self.until.is_some_and(|u| now < u) {
                            self.at -= 1;
                            self.sleep(1);
                            return Vals::new();
                        }
                    }
                    self.until = None;
                }
                Op::Return(v) => {
                    self.result = v.as_ref().map(|v| self.eval(v)).unwrap_or_default();
                    break;
                }
                Op::Call(f) => drop(self.eval(f)),
                Op::Stop => break,
            }
        }
        if TOO_LONG.get() {
            self.stopped();
            return Vals::new();
        }
        self.result
    }
    fn stopped(&self) {
        let why = if host::memory() > MEMORY { "used too much memory" } else { "ran too long without a break and would freeze the server" };
        let n = self.code.too_long.get() + 1;
        self.code.too_long.set(n);
        // only the innermost of nested functions says it
        if SAID.replace(true) {
            return;
        }
        let more = if n >= 3 { " It happened 3 times, so this part is off until the script is reloaded." } else { "" };
        host::warn(&format!(
            "{}: \"{}\" was stopped: it {why}. Is there a loop that never ends? Put a \"wait 1 tick\" into long loops.{more}",
            self.place(),
            self.code.what
        ));
    }
    fn with_input<T>(&mut self, v: &(Rc<str>, Value), f: impl FnOnce(&mut Run) -> T) -> T {
        work(1);
        self.input.push(v.clone());
        let r = f(self);
        self.input.pop();
        r
    }
    /// The same script at the same place, with variables of its own. Loops only know their current value.
    fn copy(&self) -> Run {
        let one = |l: &Loop| Loop { items: Items::Count(0), index: l.index.clone(), value: l.value.clone(), count: l.count, previous: l.previous.clone(), next: Some(None) };
        Run { event: self.event.clone(), locals: self.locals.clone(), code: self.code.clone(), at: self.at, loops: self.loops.iter().map(one).collect(), until: None, result: Vals::new(), input: vec![], reduced: vec![] }
    }
    fn sleep(self, ticks: u64) {
        let id = WAIT_ID.get();
        WAIT_ID.set(id + 1);
        WAITING.with_borrow_mut(|w| {
            if w.len() >= 50_000 {
                complain("more than 50000 scripts are waiting; new ones are stopped".into());
                return;
            }
            w.push((TICK.get() + ticks, id, self));
        });
    }
    fn start_loop(&mut self, items: Items, end: usize, value: &Option<Rc<Var>>, index: &Option<Rc<Var>>) {
        let mut l = Loop { items, index: "".into(), value: None, count: 0, previous: None, next: None };
        if l.step() {
            self.loops.push(l);
            self.loop_vars(value, index);
        } else {
            self.at = end;
        }
    }
    fn loop_vars(&mut self, value: &Option<Rc<Var>>, index: &Option<Rc<Var>>) {
        let Some(l) = self.loops.last() else { return };
        let (v, i) = (l.value.clone(), l.index.clone());
        if let Some(var) = value {
            self.set_var(var, v);
        }
        if let Some(var) = index {
            self.set_var(var, Some(match i.parse::<f64>() {
                Ok(n) => n.into(),
                Err(_) => i.into(),
            }));
        }
    }

    // ---- variables ----

    /// The name without `::*`, if it is a good one.
    fn var_name(&mut self, v: &Var) -> Option<String> {
        let mut name = String::new();
        for p in &v.name {
            match p {
                Part::Text(t) => name += t,
                Part::Expr(e) | Part::Quoted(e) => {
                    let vals = self.eval(e);
                    let mut keys = vals.iter().map(Value::key);
                    match keys.next() {
                        Some(k) => name += &k.to_lowercase(),
                        None => name += "<none>",
                    }
                    for k in keys {
                        name += ", ";
                        name += &k.to_lowercase();
                    }
                }
            }
            if name.len() > 4000 {
                return None;
            }
        }
        // an index can't make other names out of this one
        (!name.is_empty() && !name.starts_with("::") && !name.ends_with("::") && !name.ends_with("::*") && !name.contains("::::")).then_some(name)
    }
    fn vars<R>(&mut self, local: bool, f: impl FnOnce(&mut Vars) -> R) -> R {
        if local { f(&mut self.locals) } else { VARS.with_borrow_mut(f) }
    }
    pub fn get_var(&mut self, v: &Var) -> Vals {
        let Some(name) = self.var_name(v) else { return Vals::new() };
        if v.list {
            let l = self.vars(v.local, |s| s.list(&name));
            work(l.len() as u32 / 8);
            return l.into_iter().map(|x| x.1).collect();
        }
        match self.vars(v.local, |s| s.get(&name).cloned()) {
            Some(x) => smallvec![x],
            None if v.local => Vals::new(),
            None => crate::script::default_variable(&name).into_iter().collect(),
        }
    }
    pub fn set_var(&mut self, v: &Var, new: Option<Value>) {
        if let Some(name) = self.var_name(v) {
            self.vars(v.local, |s| s.set(&name, new));
        }
    }
    fn change_var(&mut self, var: &Var, mode: Mode, new: Vals, had_value: bool) {
        let Some(name) = self.var_name(var) else { return };
        let store = |v: Value| match v {
            // a slot can have something else in it later
            Value::Slot(..) => v.item().map_or(v, Value::Item),
            v => v,
        };
        if !work(new.len() as u32) {
            return;
        }
        if var.list {
            return self.vars(var.local, |s| match mode {
                Mode::Set => {
                    s.delete_list(&name);
                    s.add(&name, new.into_iter().map(store));
                }
                Mode::Add => s.add(&name, new.into_iter().map(store)),
                Mode::Delete | Mode::Reset => s.delete_list(&name),
                Mode::Remove | Mode::RemoveAll => {
                    let mut list = s.list(&name);
                    for n in &new {
                        while let Some(i) = list.iter().position(|(_, v)| value::equal(v, n) == Some(true)) {
                            let (k, _) = list.remove(i);
                            s.set(&format!("{name}::{k}"), None);
                            if mode == Mode::Remove {
                                break;
                            }
                        }
                    }
                }
            });
        }
        match mode {
            Mode::Set if new.is_empty() && had_value => self.vars(var.local, |s| s.set(&name, None)),
            Mode::Set => {
                if let Some(v) = new.into_iter().next() {
                    self.vars(var.local, |s| s.set(&name, Some(store(v))));
                }
            }
            Mode::Delete | Mode::Reset => self.vars(var.local, |s| s.set(&name, None)),
            Mode::Add | Mode::Remove | Mode::RemoveAll => {
                let mut old = self.get_var(var).into_iter().next();
                if let Some(Value::Queue(q)) = &old {
                    let mut q = q.to_vec();
                    change_list(&mut q, mode, new.into_iter().map(store).collect());
                    return self.vars(var.local, |s| s.set(&name, Some(Value::Queue(q.into()))));
                }
                let op = if mode == Mode::Add { '+' } else { '-' };
                for n in &new {
                    let start = match n {
                        Value::Span(_) => Value::Span(0),
                        Value::Text(_) if op == '+' => "".into(),
                        Value::Vector(_) => Value::Vector(Pos::default()),
                        _ => Value::Num(0.0),
                    };
                    if let Some(v) = value::arithmetic(op, old.as_ref().unwrap_or(&start), n) {
                        old = Some(v);
                    } else if let (Some(Value::Item(_) | Value::Inv(_) | Value::Player(_) | Value::Loc(_) | Value::Block(..) | Value::Entity(_) | Value::Bar(_)), _) = (&old, n) {
                        // `add 5 diamonds to {_player}`
                        let o = old.clone().unwrap();
                        crate::change::change_value(self, &o, mode, std::slice::from_ref(n));
                        return;
                    }
                }
                if let Some(v) = old.filter(|v| !matches!(v, Value::Text(t) if t.len() > LONGEST_TEXT)) {
                    self.vars(var.local, |s| s.set(&name, Some(v)));
                }
            }
        }
    }

    fn change(&mut self, mode: Mode, target: &Expr, new: Option<&Expr>) {
        let vals = new.map(|n| self.eval(n)).unwrap_or_default();
        self.change_to(mode, target, vals, new.is_some());
    }
    pub fn change_to(&mut self, mode: Mode, target: &Expr, vals: Vals, given: bool) {
        match target {
            Expr::Var(v) => {
                // `kill`-like changes of what is in the variable: `delete {_entity}` only forgets it
                self.change_var(v, mode, vals, given);
            }
            Expr::List(all, _) => all.iter().for_each(|t| self.change_to(mode, t, vals.clone(), given)),
            Expr::As(e, ..) => self.change_to(mode, e, vals, given),
            Expr::Call(def, call) if def.change.is_some() => {
                let Some((ty, f)) = &def.change else { return };
                let vals: Vals = vals.iter().filter_map(|v| v.to(*ty)).collect();
                if vals.is_empty() && given {
                    return;
                }
                f(&mut C { row: &def.row, call, run: self, all: false }, mode, &vals);
            }
            Expr::Event(name, ty, many) if self.event.def.known(name).is_some_and(|k| k.settable) => {
                let event = self.event.clone();
                match mode {
                    Mode::Set => {
                        let vals: Vals = vals.iter().filter_map(|v| v.to(*ty)).collect();
                        if !vals.is_empty() {
                            event.set(name, vals);
                        }
                    }
                    Mode::Delete | Mode::Reset => event.set(name, Vals::new()),
                    Mode::Add | Mode::Remove | Mode::RemoveAll => {
                        let mut old = event.get(name);
                        for n in vals {
                            if *many {
                                if mode == Mode::Add { old.push(n) } else { old.retain(|o| value::equal(o, &n) != Some(true)) }
                            } else if let Some(v) = old.first().and_then(|o| value::arithmetic(if mode == Mode::Add { '+' } else { '-' }, o, &n)) {
                                old = smallvec![v];
                            }
                        }
                        event.set(name, old);
                    }
                }
            }
            other => {
                for v in self.eval(other) {
                    crate::change::change_value(self, &v, mode, &vals);
                }
            }
        }
    }

    // ---- values ----

    pub fn one(&mut self, e: &Expr) -> Option<Value> {
        self.eval(e).into_iter().next()
    }
    /// The values with their indices, for loops.
    fn indexed(&mut self, e: &Expr) -> Vec<(Rc<str>, Value)> {
        if let Expr::Var(v) = e {
            if v.list {
                let Some(name) = self.var_name(v) else { return vec![] };
                return self.vars(v.local, |s| s.list(&name));
            }
        }
        self.eval(e).into_iter().enumerate().map(|(i, v)| ((i + 1).to_string().into(), v)).collect()
    }
    /// A list variable with its indices.
    pub fn pairs(&mut self, v: &Var) -> Vec<(Rc<str>, Value)> {
        let Some(name) = self.var_name(v) else { return vec![] };
        self.vars(v.local, |s| s.list(&name))
    }
    pub fn pairs_of(&mut self, e: &Expr) -> Vec<(Rc<str>, Value)> {
        self.indexed(e)
    }
    /// How many values a list and the lists in it have.
    pub fn deep_size(&mut self, e: &Expr) -> usize {
        let Expr::Var(v) = e else { return self.eval(e).len() };
        let Some(name) = self.var_name(v) else { return 0 };
        self.vars(v.local, |s| s.deep_size(&name))
    }
    pub fn set_in_list(&mut self, v: &Var, index: &str, new: Value) {
        if let Some(name) = self.var_name(v) {
            self.vars(v.local, |s| s.set(&format!("{name}::{index}"), Some(new)));
        }
    }
    pub fn has_list(&mut self, v: &Var) -> bool {
        self.var_name(v).is_some_and(|name| self.vars(v.local, |s| s.has_list(&name)))
    }
    /// Names of what is in a list, as `{list::*}` or another expression.
    pub fn indices(&mut self, e: &Expr) -> Vec<Rc<str>> {
        match e {
            Expr::As(e, ..) => self.indices(e),
            Expr::Var(v) if v.list => self.var_name(v).map(|n| self.vars(v.local, |s| s.indices(&n))).unwrap_or_default(),
            e => self.indexed(e).into_iter().map(|x| x.0).collect(),
        }
    }
    pub fn text(&mut self, parts: &[Part]) -> String {
        let mut out = String::new();
        for p in parts {
            match p {
                Part::Text(t) => out += t,
                Part::Quoted(e) => {
                    let part = self.text(&[Part::Expr(e.clone())]);
                    let json = serde_json::to_string(&part).unwrap_or_default();
                    out += json.trim_start_matches('"').strip_suffix('"').unwrap_or_default();
                }
                Part::Expr(e) => {
                    let vals = self.eval(e);
                    if vals.is_empty() {
                        out += "<none>";
                    }
                    for (i, v) in vals.iter().enumerate() {
                        if i > 0 {
                            out += if i + 1 < vals.len() { ", " } else { " and " };
                        }
                        out += &v.show();
                        if out.len() > LONGEST_TEXT {
                            return String::new();
                        }
                    }
                }
            }
        }
        crate::text::gradients(out)
    }
    pub fn eval(&mut self, e: &Expr) -> Vals {
        if !work(1) {
            return Vals::new();
        }
        match e {
            Expr::Lit(v) => smallvec![v[0].clone()],
            Expr::Text(parts) => match &parts[..] {
                [Part::Text(t)] => smallvec![Value::Text(t.clone())],
                parts => smallvec![self.text(parts).into()],
            },
            Expr::Var(v) => self.get_var(v),
            // one of them by chance; conditions look at all
            Expr::List(all, true) => {
                let e = &all[host::random(0, all.len() as i64 - 1) as usize];
                self.eval(e)
            }
            Expr::List(all, false) => {
                let mut out = Vals::new();
                for e in all {
                    out.extend(self.eval(e));
                }
                out
            }
            Expr::Call(def, call) => {
                let r = (def.get)(&mut C { row: &def.row, call, run: self, all: false });
                work(r.len() as u32 / 4);
                r
            }
            Expr::Event(name, _, _) => self.event.get(name),
            Expr::Loop(n, what, _) => {
                let Some(l) = self.loops.get_mut(*n) else { return Vals::new() };
                let v = match what {
                    Looped::Value => l.value.clone(),
                    Looped::Index => Some(l.index.clone().into()),
                    Looped::Count => Some((l.count as f64).into()),
                    Looped::Previous => l.previous.clone(),
                    Looped::Next => {
                        if l.next.is_none() {
                            let n = l.take();
                            l.next = Some(n);
                        }
                        l.next.clone().flatten().map(|n| n.1)
                    }
                };
                v.into_iter().collect()
            }
            Expr::Arg(n, ..) => self.event.args.get(*n).cloned().unwrap_or_default(),
            Expr::Args(_) => self.event.args.iter().flatten().cloned().collect(),
            Expr::Function(name, args, ..) => {
                let args = args.iter().map(|a| a.as_ref().map(|a| self.indexed(a))).collect();
                call_function(name, args, &self.event)
            }
            Expr::BuiltIn(def, args) => {
                let args: Vec<Vals> = args.iter().map(|a| a.as_ref().map(|a| self.eval(a)).unwrap_or_default()).collect();
                (def.run)(&args)
            }
            Expr::Math(op, a, b) => {
                let (a, b) = (self.one(a), self.one(b));
                let (a, b) = match (a, b) {
                    (Some(a), Some(b)) => (a, b),
                    // something unset counts as nothing
                    (Some(a), None) if "+-".contains(*op) => return smallvec![a],
                    (None, Some(Value::Num(n))) => (0.0.into(), n.into()),
                    (None, Some(b)) if *op == '+' => return smallvec![b],
                    (Some(a), None) => (a, 0.0.into()),
                    _ => return smallvec![0.0.into()],
                };
                value::arithmetic(*op, &a, &b).filter(|v| !matches!(v, Value::Text(t) if t.len() > LONGEST_TEXT)).into_iter().collect()
            }
            Expr::Choose(c, a, b) => {
                let e = if self.test(c) { a } else { b };
                self.eval(e)
            }
            Expr::Else(a, b) => {
                let v = self.eval(a);
                if v.is_empty() { self.eval(b) } else { v }
            }
            Expr::Test(c) => smallvec![self.test(c).into()],
            Expr::Where(list, cond) => {
                let all = self.indexed(list);
                all.into_iter().filter(|v| self.with_input(v, |r| r.test(cond))).map(|v| v.1).collect()
            }
            Expr::Map(list, new) => {
                let all = self.indexed(list);
                all.iter().flat_map(|v| self.with_input(v, |r| r.eval(new))).take(200_000).collect()
            }
            Expr::Reduce(list, new) => {
                let mut all = self.indexed(list).into_iter();
                let mut so_far = all.next().map(|v| v.1);
                for v in all {
                    self.reduced.extend(so_far.take());
                    so_far = self.with_input(&v, |r| r.eval(new)).into_iter().next();
                    self.reduced.pop();
                    if so_far.is_none() {
                        break;
                    }
                }
                so_far.into_iter().collect()
            }
            Expr::Reduced => self.reduced.last().cloned().into_iter().collect(),
            Expr::InputIndex => self.input.last().map(|v| Value::Text(v.0.clone())).into_iter().collect(),
            Expr::Last(what) => last(what).into_iter().collect(),
            Expr::Input => self.input.last().map(|v| v.1.clone()).into_iter().collect(),
            Expr::As(e, ty, many) => {
                let mut v: Vals = self.eval(e).iter().filter_map(|v| v.to(*ty)).collect();
                if !many {
                    v.truncate(1);
                }
                v
            }
        }
    }
    pub fn test(&mut self, c: &Cond) -> bool {
        match c {
            Cond::Call(def, call) => (def.test)(&mut C { row: &def.row, call, run: self, all: true }) != call.tags.contains(&"not"),
            Cond::All(all) => all.iter().all(|c| self.test(c)),
            Cond::Any(all) => all.iter().any(|c| self.test(c)),
            Cond::Not(c) => !self.test(c),
            Cond::Value(e) => matches!(self.one(e), Some(Value::Bool(true))),
        }
    }
}

/// Adds to or removes from a queue or list.
pub fn change_list(list: &mut Vec<Value>, mode: Mode, new: Vals) {
    work((list.len() + new.len()) as u32 / 8);
    for n in new {
        let same = |v: &Value| value::equal(v, &n) == Some(true);
        match mode {
            Mode::Add => list.push(n),
            Mode::Remove => {
                if let Some(i) = list.iter().position(same) {
                    list.remove(i);
                }
            }
            _ => list.retain(|v| !same(v)),
        }
    }
}
/// Runs a function that was found by its name, one from a script or one that is always there.
pub fn call_by_name(run: &mut Run, name: &str, given: Option<&Expr>) -> Vals {
    let built_in = crate::syntax::Table::all().functions.iter().find(|f| f.name.eq_ignore_ascii_case(name));
    let script = crate::script::function(name);
    let signature = match (&script, built_in) {
        (Some(f), _) => f.signature.clone(),
        (_, Some(f)) => match crate::script::signature_of(f) {
            Ok(s) => Rc::new(s),
            Err(_) => return Vals::new(),
        },
        _ => {
            complain(format!("{}: there is no function {name}()", run.place()));
            return Vals::new();
        }
    };
    // values joined with "and" are one argument each; so are those of a list if there are several parameters
    let mut args: Vec<Option<Vec<(Rc<str>, Value)>>> = match given {
        None => vec![],
        Some(Expr::List(all, false)) if signature.parameters.len() > 1 => all.iter().map(|a| Some(run.indexed(a))).collect(),
        Some(e) if signature.parameters.len() > 1 => run.indexed(e).into_iter().map(|v| Some(vec![v])).collect(),
        Some(e) => vec![Some(run.indexed(e))],
    };
    if args.len() > signature.parameters.len() {
        complain(format!("{}: the function {name}() takes {} arguments, not {}", run.place(), signature.parameters.len(), args.len()));
        return Vals::new();
    }
    args.resize(signature.parameters.len(), None);
    for (a, p) in args.iter_mut().zip(&signature.parameters) {
        if let Some(v) = a {
            v.retain(|v| v.1.to(p.ty).is_some());
        }
        if a.as_ref().is_none_or(Vec::is_empty) && p.default.is_none() && !p.optional {
            complain(format!("{}: the function {name}() needs {} for \"{}\"", run.place(), p.ty, p.name));
            return Vals::new();
        }
    }
    match built_in.filter(|_| script.is_none()) {
        Some(f) => {
            let args = args.into_iter().zip(&signature.parameters).map(|(a, p)| match a {
                Some(a) if !a.is_empty() => a.iter().filter_map(|v| v.1.to(p.ty)).collect(),
                _ => p.default.as_ref().map(|d| run.eval(d)).unwrap_or_default(),
            });
            let args: Vec<Vals> = args.collect();
            (f.run)(&args)
        }
        None => {
            let event = run.event.clone();
            call_function(name, args, &event)
        }
    }
}

/// Runs a function of a script.
pub fn call_function(name: &str, args: Vec<Option<Vec<(Rc<str>, Value)>>>, event: &Rc<Event>) -> Vals {
    let Some(f) = crate::script::function(name) else { return Vals::new() };
    if DEPTH.get() >= DEEPEST {
        complain(format!("the function \"{name}\" calls itself too often; stopped after {DEEPEST} calls inside each other"));
        return Vals::new();
    }
    let mut run = Run::new(&f.code, event.clone());
    for (p, a) in f.parameters.iter().zip(args.into_iter().chain(std::iter::repeat(None))) {
        let vals = match a {
            Some(a) if !a.is_empty() => a,
            _ => p.default.as_ref().map(|d| run.indexed(d)).unwrap_or_default(),
        };
        let vals = vals.into_iter().filter_map(|(i, v)| Some((i, v.to(p.ty)?)));
        if p.many {
            vals.for_each(|(i, v)| run.locals.set(&format!("{}::{i}", p.name), Some(v)));
        } else if let Some((_, v)) = vals.into_iter().next() {
            run.locals.set(&p.name, Some(v));
        }
    }
    DEPTH.set(DEPTH.get() + 1);
    let mut r = run.go();
    DEPTH.set(DEPTH.get() - 1);
    if let Some((ty, many)) = f.returns {
        r = r.iter().filter_map(|v| v.to(ty)).collect();
        if !many {
            r.truncate(1);
        }
    }
    r
}

pub fn tick() -> u64 {
    TICK.get()
}
/// Goes on with scripts that waited long enough. Call it every tick.
pub fn next_tick() {
    let now = TICK.get() + 1;
    TICK.set(now);
    let mut ready = WAITING.with_borrow_mut(|w| {
        if w.iter().any(|x| x.0 <= now) { w.extract_if(.., |x| x.0 <= now).collect::<Vec<_>>() } else { vec![] }
    });
    ready.sort_by_key(|x| (x.0, x.1));
    let mut ready = ready.into_iter();
    for (_, _, run) in ready.by_ref() {
        run.go();
        if TOO_LONG.get() {
            break;
        }
    }
    // no time left: the others go on in the next tick
    WAITING.with_borrow_mut(|w| w.extend(ready));
}
/// Forgets what waits in scripts that are gone.
pub fn forget_waiting() {
    WAITING.with_borrow_mut(|w| w.retain(|x| !x.2.code.gone.get()));
}
/// How many scripts wait.
pub fn waiting() -> usize {
    WAITING.with_borrow(Vec::len)
}

/// What the code of a table row works with: the values in its slots, the event and the running script.
pub struct C<'a> {
    pub row: &'static Row,
    pub call: &'a Call,
    pub run: &'a mut Run,
    /// It is a condition, which looks at all values of `a or b`.
    pub all: bool,
}
impl C<'_> {
    fn ty(&self, slot: usize) -> Ty {
        self.row.patterns.get(self.call.pattern).and_then(|p| p.slots.get(slot)).map_or(types::ANY, |s| s.ty)
    }
    pub fn expr(&self, slot: usize) -> Option<Rc<Expr>> {
        self.call.args.get(slot).cloned().flatten()
    }
    /// Was something written there?
    pub fn has(&self, slot: usize) -> bool {
        self.expr(slot).is_some()
    }
    pub fn tag(&self, name: &str) -> bool {
        self.call.tags.contains(&name)
    }
    pub fn pattern(&self) -> usize {
        self.call.pattern
    }
    /// The values are joined with `or`.
    pub fn is_or(&self, slot: usize) -> bool {
        matches!(self.expr(slot).as_deref(), Some(Expr::List(_, true)))
    }
    pub fn vals(&mut self, slot: usize) -> Vals {
        let Some(e) = self.expr(slot) else { return Vals::new() };
        let ty = self.ty(slot);
        let v = match &*e {
            Expr::List(all, true) if self.all => all.iter().flat_map(|e| self.run.eval(e)).collect(),
            e => self.run.eval(e),
        };
        if ty == types::ANY {
            return v;
        }
        v.iter().filter_map(|v| v.to(ty)).collect()
    }
    /// Like `vals`, but with all meanings of words such as `stone`.
    pub fn meanings(&mut self, slot: usize) -> Vec<Vals> {
        fn go(run: &mut Run, e: &Expr) -> Vec<Vals> {
            match e {
                Expr::Lit(v) => vec![v.iter().cloned().collect()],
                Expr::List(all, _) => all.iter().flat_map(|e| go(run, e)).collect(),
                e => run.eval(e).into_iter().map(|v| smallvec![v]).collect(),
            }
        }
        self.expr(slot).map(|e| go(self.run, &e)).unwrap_or_default()
    }
    pub fn one(&mut self, slot: usize) -> Option<Value> {
        self.vals(slot).into_iter().next()
    }
    pub fn num(&mut self, slot: usize) -> Option<f64> {
        self.one(slot)?.num()
    }
    pub fn int(&mut self, slot: usize) -> Option<i32> {
        self.num(slot).map(|n| n.floor() as i32)
    }
    pub fn text(&mut self, slot: usize) -> Option<Rc<str>> {
        self.one(slot).map(|v| v.show())
    }
    pub fn texts(&mut self, slot: usize) -> Vec<Rc<str>> {
        self.vals(slot).iter().map(Value::show).collect()
    }
    /// Text ready to send to players.
    pub fn say(&mut self, slot: usize) -> Option<String> {
        self.text(slot).map(|t| text::out(&t))
    }
    pub fn players(&mut self, slot: usize) -> Vec<Player> {
        self.vals(slot).iter().filter_map(|v| if let Value::Player(p) = v { Some(*p) } else { v.entity()?.as_player() }).collect()
    }
    pub fn entities(&mut self, slot: usize) -> Vec<Entity> {
        self.vals(slot).iter().filter_map(Value::entity).collect()
    }
    pub fn entity(&mut self, slot: usize) -> Option<Entity> {
        self.entities(slot).into_iter().next()
    }
    pub fn blocks(&mut self, slot: usize) -> Vec<(World, BlockPos)> {
        self.vals(slot).iter().filter_map(|v| if let Value::Block(w, p, _) = v { Some((*w, *p)) } else { v.location().map(|l| (l.world, l.pos.block())) }).collect()
    }
    pub fn locations(&mut self, slot: usize) -> Vec<Location> {
        self.vals(slot).iter().filter_map(Value::location).collect()
    }
    pub fn location(&mut self, slot: usize) -> Option<Location> {
        self.locations(slot).into_iter().next()
    }
    /// Places such as `above the player` or `at {home}`: a direction in one slot and what it starts from in the next.
    pub fn places(&mut self, dir: usize, from: usize) -> Vec<Location> {
        let steps = match self.one(dir) {
            Some(Value::Dir(d)) => Some(d),
            _ => None,
        };
        let from = self.locations(from);
        match steps {
            Some(s) => from.into_iter().map(|l| value_move(l, &s)).collect(),
            None => from,
        }
    }
    pub fn item(&mut self, slot: usize) -> Option<Rc<ItemValue>> {
        self.one(slot)?.item()
    }
    pub fn items(&mut self, slot: usize) -> Vec<Rc<ItemValue>> {
        self.vals(slot).iter().filter_map(Value::item).collect()
    }
    pub fn inventory(&mut self, slot: usize) -> Option<Inv> {
        match self.one(slot)?.to(types::INV)? {
            Value::Inv(i) => Some(i),
            _ => None,
        }
    }
    pub fn world(&mut self, slot: usize) -> Option<World> {
        let e = self.expr(slot)?;
        match self.run.one(&e)? {
            Value::World(w) => Some(w),
            Value::Text(t) => value::world(&t),
            v => v.location().map(|l| l.world),
        }
    }
    /// Milliseconds.
    pub fn span(&mut self, slot: usize) -> Option<i64> {
        match self.one(slot)? {
            Value::Span(s) => Some(s),
            _ => None,
        }
    }
    /// A time as ticks.
    pub fn ticks(&mut self, slot: usize) -> Option<u32> {
        self.span(slot).map(|s| (s / 50).clamp(0, 2_000_000_000) as u32)
    }
    pub fn ev(&self, name: &str) -> Option<Value> {
        self.run.event.one(name)
    }
    pub fn ev_player(&self) -> Option<Player> {
        match self.ev("player")? {
            Value::Player(p) => Some(p),
            _ => None,
        }
    }
    /// What the property gives for one thing, while it is being changed.
    pub fn again(&mut self, of: &Value) -> Option<Value> {
        let def = crate::syntax::Table::all().expressions.iter().find(|e| std::ptr::eq(&e.row, self.row))?;
        let call = Call { args: vec![Some(Rc::new(Expr::Lit(vec![of.clone()])))], tags: self.call.tags.clone(), texts: self.call.texts.clone(), pattern: self.call.pattern };
        let r = (def.get)(&mut C { row: self.row, call: &call, run: self.run, all: false });
        r.into_iter().next()
    }
    /// For filters of events: nothing was asked for, or one of the values fits.
    pub fn fits(&mut self, slot: usize, name: &str) -> bool {
        if !self.has(slot) {
            return true;
        }
        let have = self.run.event.get(name);
        let want: Vec<Value> = self.meanings(slot).into_iter().flatten().collect();
        have.iter().any(|h| want.iter().any(|w| match (h, w) {
            (Value::Block(_, _, Some(k)), Value::Item(i)) => {
                let name = k.split('[').next().unwrap_or(k);
                i.kinds.iter().any(|w| value::block_is(name, k, w))
            }
            _ => value::equal(h, w) == Some(true),
        }))
    }
}
/// Goes some steps from a place.
pub fn value_move(mut l: Location, steps: &[value::Step]) -> Location {
    for s in steps {
        let d = match *s {
            value::Step::World(x, y, z) => Pos::new(x, y, z),
            value::Step::Look(forward, right, level) => {
                let flat = Location { pitch: 0.0, ..l };
                let f = if level { flat.direction() } else { l.direction() };
                let f0 = flat.direction();
                f * forward + Pos::new(-f0.z, 0.0, f0.x) * right
            }
        };
        l.pos = l.pos + d;
    }
    l
}
