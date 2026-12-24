//! The table of everything scripts can use. The rows are in `table/`; one row is one call here:
//!
//! ```ignore
//! t.effect(&["kill %entities%"], "Kills mobs or players.", "kill the target", |c| c.entities(0).iter().for_each(|e| e.kill()));
//! ```
use crate::pattern::{Pattern, words};
use crate::run::C;
use crate::types::{self, Ty};
use crate::value::{IntoVals, Vals, Value};
use std::collections::HashMap;

/// What all rows have.
#[cfg_attr(not(test), allow(dead_code))] // the guide needs the texts
pub struct Row {
    pub patterns: Vec<Pattern>,
    pub doc: &'static str,
    pub example: &'static str,
    /// Heading in the guide.
    pub group: &'static str,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Set,
    Add,
    Remove,
    RemoveAll,
    Delete,
    Reset,
}
/// What an effect does. Most are plain code, a few steer the script itself.
pub enum Effect {
    Run(Box<dyn Fn(&mut C)>),
    /// Numbers of the slots with the thing to change and the new value.
    Change(Mode, usize, Option<usize>),
    Wait,
    WaitUntil,
    Stop,
    Return,
    Continue,
    Exit,
    DoIf,
}
pub struct EffectDef {
    pub row: Row,
    pub effect: Effect,
    /// Lines below it belong to it, as for `spawn a zombie:`. What it made is the last thing with this name.
    pub body: Option<&'static str>,
}
pub struct ConditionDef {
    pub row: Row,
    pub test: Box<dyn Fn(&mut C) -> bool>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Many {
    One,
    Many,
    /// As many as this slot.
    As(usize),
    /// Known only when it runs; fits everywhere.
    Unknown,
}
pub type Change = Box<dyn Fn(&mut C, Mode, &[Value])>;
pub struct ExpressionDef {
    pub row: Row,
    pub ty: Ty,
    pub many: Many,
    pub get: Box<dyn Fn(&mut C) -> Vals>,
    /// What it can be set to, and how.
    pub change: Option<(Ty, Change)>,
    /// It has the type of this slot.
    pub like: Option<usize>,
}
/// One thing an event knows, such as `victim`.
pub struct Known {
    /// The first is the one the code uses.
    pub names: Vec<&'static str>,
    pub ty: Ty,
    pub many: bool,
    pub settable: bool,
}
pub struct EventDef {
    pub row: Row,
    pub source: Source,
    pub knows: Vec<Known>,
    pub cancel: bool,
    /// Does it fit what the script asked for, as in `on break of stone`?
    pub filter: Option<Box<dyn Fn(&mut C) -> bool>>,
}
/// Where an event comes from: one of Gourd's, or something that is checked every tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Join,
    FirstJoin,
    Quit,
    Chat,
    Command,
    Move,
    BlockBreak,
    BlockPlace,
    Click,
    HitBlock,
    Consume,
    Damage,
    Death,
    Respawn,
    Drop,
    Pickup,
    InventoryClick,
    InventoryClose,
    InventoryOpen,
    Spawn,
    Sneak,
    Sprint,
    Flight,
    Held,
    Explode,
    ProjectileHit,
    GameMode,
    Level,
    Food,
    WorldChange,
    Weather,
    Jump,
    Swing,
    Teleport,
    RideMove,
    Mount,
    Dismount,
    SwapHands,
    SignEdit,
    Craft,
    Enchant,
    GainXp,
    Heal,
    Lightning,
    EnterBed,
    LeaveBed,
    Shoot,
    Target,
    Fish,
    Tame,
    Bucket,
    BlockBurn,
    Ignite,
    Grow,
    LeavesDecay,
    StepOn,
    ItemSpawn,
    ToolBreak,
    Advancement,
    TabComplete,
    Load,
    Unload,
    ServerStart,
    ServerStop,
    Every,
    At,
    /// For the code of commands and functions.
    None,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Section {
    If,
    IfAll,
    IfAny,
    ElseIf,
    ElseIfAll,
    ElseIfAny,
    Else,
    Then,
    Times,
    Loop,
    ForEach,
    ForPair,
    While,
    DoWhile,
}
pub struct SectionDef {
    pub row: Row,
    pub section: Section,
}

/// Finds the rows that could match a line without trying all of them.
#[derive(Default)]
struct Index {
    words: HashMap<String, Vec<(u16, u8)>>,
    always: Vec<(u16, u8)>,
}
impl Index {
    fn new<'a>(rows: impl Iterator<Item = &'a Row>) -> Self {
        let mut index = Self::default();
        for (n, r) in rows.enumerate() {
            for (m, p) in r.patterns.iter().enumerate() {
                let at = (n as u16, m as u8);
                match &p.words {
                    Some(w) => w.iter().for_each(|w| index.words.entry(w.clone()).or_default().push(at)),
                    None => index.always.push(at),
                }
            }
        }
        index
    }
    fn find(&self, text: &str) -> Vec<(usize, usize)> {
        let mut out = self.always.clone();
        for w in words(text) {
            if let Some(rows) = self.words.get(w) {
                out.extend(rows);
            }
        }
        out.sort_unstable();
        out.dedup();
        out.into_iter().map(|(a, b)| (a as usize, b as usize)).collect()
    }
}

#[derive(Default)]
pub struct Table {
    group: &'static str,
    pub effects: Vec<EffectDef>,
    pub conditions: Vec<ConditionDef>,
    pub expressions: Vec<ExpressionDef>,
    pub events: Vec<EventDef>,
    pub sections: Vec<SectionDef>,
    pub functions: Vec<FunctionDef>,
    /// What commands and functions know.
    pub command: Option<&'static EventDef>,
    pub in_function: Option<&'static EventDef>,
    pub suggestions: Option<&'static EventDef>,
    /// Things that aren't rows of patterns, only for the guide.
    pub notes: Vec<Row>,
    effect_index: Index,
    condition_index: Index,
    expression_index: Index,
    event_index: Index,
    section_index: Index,
}
/// A function that is always there, such as `max(1, 2)`.
#[cfg_attr(not(test), allow(dead_code))] // the guide needs the texts
pub struct FunctionDef {
    pub name: &'static str,
    /// As in a script: `a: number, b: number = 1`.
    pub parameters: &'static str,
    pub ty: Ty,
    pub many: bool,
    pub doc: &'static str,
    pub example: &'static str,
    pub run: Box<dyn Fn(&[Vals]) -> Vals>,
}

/// What code of effects can end with, so that `?` works.
pub trait Done {
    fn done(self);
}
impl Done for () {
    fn done(self) {}
}
impl Done for Option<()> {
    fn done(self) {}
}

type Patterns = &'static [&'static str];
impl Table {
    pub fn all() -> &'static Table {
        thread_local!(static TABLE: &'static Table = Box::leak(Box::new(crate::table::table())));
        TABLE.with(|t| *t)
    }
    /// Starts a new heading in the guide.
    pub fn group(&mut self, name: &'static str) {
        self.group = name;
    }
    fn row(&self, patterns: Patterns, doc: &'static str, example: &'static str) -> Row {
        Row { patterns: patterns.iter().map(|p| Pattern::new(p)).collect(), doc, example, group: self.group }
    }

    pub fn effect<R: Done>(&mut self, patterns: Patterns, doc: &'static str, example: &'static str, f: impl Fn(&mut C) -> R + 'static) -> &mut EffectDef {
        self.control(patterns, doc, example, Effect::Run(Box::new(move |c| f(c).done())))
    }
    pub fn control(&mut self, patterns: Patterns, doc: &'static str, example: &'static str, effect: Effect) -> &mut EffectDef {
        let row = self.row(patterns, doc, example);
        self.effects.push(EffectDef { row, effect, body: None });
        self.effects.last_mut().unwrap()
    }
    /// The code answers for the positive form; the tag `not` turns it around.
    pub fn condition(&mut self, patterns: Patterns, doc: &'static str, example: &'static str, f: impl Fn(&mut C) -> bool + 'static) {
        let row = self.row(patterns, doc, example);
        self.conditions.push(ConditionDef { row, test: Box::new(f) });
    }
    /// A condition about each value of the first slot. All must fit, or any if they are joined with `or`.
    pub fn check(&mut self, patterns: Patterns, doc: &'static str, example: &'static str, f: impl Fn(&Value, &mut C) -> bool + 'static) {
        self.condition(patterns, doc, example, move |c| {
            let (list, any) = (c.vals(0), c.is_or(0));
            let not = c.tag("not");
            // "bob and amy aren't online" means that neither is
            let mut test = |v: &Value| f(v, c) != not;
            let ok = !list.is_empty() && if any { list.iter().any(&mut test) } else { list.iter().all(&mut test) };
            ok != not
        });
    }
    pub fn expression<R: IntoVals>(
        &mut self,
        patterns: Patterns,
        ty: Ty,
        many: Many,
        doc: &'static str,
        example: &'static str,
        f: impl Fn(&mut C) -> R + 'static,
    ) -> &mut ExpressionDef {
        let row = self.row(patterns, doc, example);
        self.expressions.push(ExpressionDef { row, ty, many, get: Box::new(move |c| f(c).vals()), change: None, like: None });
        self.expressions.last_mut().unwrap()
    }
    /// Something that belongs to something else: `health of player` and `player's health`. `of` is its pattern slot.
    pub fn property<R: IntoVals>(
        &mut self,
        name: &'static str,
        of: &'static str,
        ty: Ty,
        doc: &'static str,
        example: &'static str,
        f: impl Fn(&Value, &mut C) -> R + 'static,
    ) -> &mut ExpressionDef {
        // both forms as patterns; they live as long as the plugin
        let a: &'static str = format!("[the] {name} of %{of}%").leak();
        let b: &'static str = format!("%{of}%'[s] {name}").leak();
        let list: Patterns = vec![a, b].leak();
        let row = self.row(list, doc, example);
        let get = move |c: &mut C| {
            let mut out = Vals::new();
            for v in c.vals(0) {
                out.extend(f(&v, c).vals());
            }
            out
        };
        self.expressions.push(ExpressionDef { row, ty, many: Many::As(0), get: Box::new(get), change: None, like: None });
        self.expressions.last_mut().unwrap()
    }
    /// `knows` lists what the event knows: `player:player, message|text:text=`. A `=` at the end means it can be changed.
    pub fn event(&mut self, patterns: Patterns, source: Source, knows: &'static str, doc: &'static str, example: &'static str) -> &mut EventDef {
        let row = self.row(patterns, doc, example);
        let knows = knows
            .split(", ")
            .filter(|k| !k.is_empty())
            .map(|k| {
                let (names, ty) = k.split_once(':').unwrap_or_else(|| panic!("a type is missing in {k:?}"));
                let settable = ty.ends_with('=');
                let (ty, many) = types::by_names(ty.trim_end_matches('=')).unwrap_or_else(|| panic!("unknown type in {k:?}"));
                Known { names: names.split('|').collect(), ty, many, settable }
            })
            .collect();
        self.events.push(EventDef { row, source, knows, cancel: false, filter: None });
        self.events.last_mut().unwrap()
    }
    pub fn section(&mut self, patterns: Patterns, section: Section, doc: &'static str, example: &'static str) {
        let row = self.row(patterns, doc, example);
        self.sections.push(SectionDef { row, section });
    }
    pub fn function<R: IntoVals>(
        &mut self,
        name: &'static str,
        parameters: &'static str,
        ty: &'static str,
        doc: &'static str,
        example: &'static str,
        f: impl Fn(&[Vals]) -> R + 'static,
    ) {
        let (ty, many) = types::by_names(ty).unwrap_or_else(|| panic!("unknown type {ty:?}"));
        self.functions.push(FunctionDef { name, parameters, ty, many, doc, example, run: Box::new(move |a| f(a).vals()) });
    }
    /// Only for the guide: something the parser itself knows. The patterns are shown as they are.
    pub fn note(&mut self, patterns: Patterns, doc: &'static str, example: &'static str) {
        let patterns = patterns.iter().map(|p| Pattern { source: p, els: vec![], slots: vec![], words: None }).collect();
        self.notes.push(Row { patterns, doc, example, group: self.group });
    }

    pub fn finish(mut self) -> Self {
        self.effect_index = Index::new(self.effects.iter().map(|r| &r.row));
        self.condition_index = Index::new(self.conditions.iter().map(|r| &r.row));
        self.expression_index = Index::new(self.expressions.iter().map(|r| &r.row));
        self.event_index = Index::new(self.events.iter().map(|r| &r.row));
        self.section_index = Index::new(self.sections.iter().map(|r| &r.row));
        self
    }
    // these find rows and pattern numbers that could match a text in lower case
    pub fn find_effects(&self, text: &str) -> Vec<(usize, usize)> {
        self.effect_index.find(text)
    }
    pub fn find_conditions(&self, text: &str) -> Vec<(usize, usize)> {
        self.condition_index.find(text)
    }
    pub fn find_expressions(&self, text: &str) -> Vec<(usize, usize)> {
        self.expression_index.find(text)
    }
    pub fn find_events(&self, text: &str) -> Vec<(usize, usize)> {
        self.event_index.find(text)
    }
    pub fn find_sections(&self, text: &str) -> Vec<(usize, usize)> {
        self.section_index.find(text)
    }
}

impl std::fmt::Debug for ExpressionDef {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "ExpressionDef({:?})", self.row.patterns[0].source)
    }
}
impl std::fmt::Debug for EffectDef {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "EffectDef({:?})", self.row.patterns[0].source)
    }
}
impl std::fmt::Debug for ConditionDef {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "ConditionDef({:?})", self.row.patterns[0].source)
    }
}
impl std::fmt::Debug for EventDef {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "EventDef({:?})", self.row.patterns[0].source)
    }
}
impl std::fmt::Debug for FunctionDef {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "FunctionDef({:?})", self.name)
    }
}
impl EffectDef {
    /// Lines below it belong to it and can call what it made `event-entity` and so on.
    pub fn with_body(&mut self, last: &'static str) {
        self.body = Some(last);
    }
}
impl ExpressionDef {
    /// It can be changed, and does it all itself.
    pub fn changed(&mut self, to: Ty, f: impl Fn(&mut C, Mode, &[Value]) + 'static) -> &mut Self {
        self.change = Some((to, Box::new(f)));
        self
    }
    /// It can be changed: `set` gets the thing it belongs to and the new value, or `None` for deleting and resetting.
    /// Adding and removing work by themselves.
    pub fn settable(&mut self, to: Ty, set: impl Fn(&Value, Option<&Value>, &mut C) + 'static) -> &mut Self {
        self.changed(to, move |c, mode, new| {
            for v in c.vals(0) {
                match mode {
                    Mode::Delete | Mode::Reset => set(&v, None, c),
                    Mode::Set => {
                        if let Some(n) = new.first() {
                            set(&v, Some(n), c);
                        }
                    }
                    Mode::Add | Mode::Remove | Mode::RemoveAll => {
                        let mut old = c.again(&v).unwrap_or(Value::Num(0.0));
                        for n in new {
                            old = crate::value::arithmetic(if mode == Mode::Add { '+' } else { '-' }, &old, n).unwrap_or(old);
                        }
                        set(&v, Some(&old), c);
                    }
                }
            }
        })
    }
    /// It gives the same type as what is in this slot.
    pub fn like(&mut self, slot: usize) -> &mut Self {
        self.like = Some(slot);
        self
    }
    pub fn many(&mut self) -> &mut Self {
        self.many = Many::Many;
        self
    }
}
impl EventDef {
    pub fn cancellable(&mut self) -> &mut Self {
        self.cancel = true;
        self
    }
    pub fn filter(&mut self, f: impl Fn(&mut C) -> bool + 'static) -> &mut Self {
        self.filter = Some(Box::new(f));
        self
    }
    pub fn known(&self, name: &str) -> Option<&Known> {
        self.knows.iter().find(|k| k.names.contains(&name))
    }
}
