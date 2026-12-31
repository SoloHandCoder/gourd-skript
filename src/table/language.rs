//! Conditions, loops, variables, lists, numbers, dates and functions.
use crate::host;
use crate::parse::ty_of;
use crate::run::{C, Expr};
use crate::syntax::{Effect, Many, Mode, Section, Table};
use crate::types::*;
use crate::value::{self, Vals, Value, compare, equal};
use gourd_plugin::Pos;
use std::cmp::Ordering;
use std::rc::Rc;

pub fn sections(t: &mut Table) {
    t.group("If, loops and waiting");
    t.section(&["if (any|at least one [of])", "if any of"], Section::IfAny, "Runs `then:` if at least one of the conditions below is true.", "if any:\n    player is sneaking\n    player is flying\nthen:\n    send \"hi\"");
    t.section(&["if [all]"], Section::IfAll, "Runs `then:` if all conditions below are true.", "if all:\n    player is sneaking\n    player is on ground\nthen:\n    send \"hi\"");
    t.section(&["if <.+>"], Section::If, "Runs the lines below only if something is true.", "if player is op:\n    send \"Hello boss\"\nelse if player has permission \"vip\":\n    send \"Hello VIP\"\nelse:\n    send \"Hello\"");
    t.section(&["else if (any|at least one [of])"], Section::ElseIfAny, "Another try: one of the conditions below it must be true.", "if {_x} is 1:\n    send \"one\"\nelse if any:\n    {_x} is 2\n    {_x} is 3\nthen:\n    send \"two or three\"");
    t.section(&["else if [all]"], Section::ElseIfAll, "Another try: all conditions below it must be true.", "if {_x} is 1:\n    send \"one\"\nelse if all:\n    {_x} > 1\n    {_x} < 9\nthen:\n    send \"some\"");
    t.section(&["else if <.+>"], Section::ElseIf, "Another try if the `if` before was not true.", "if {_x} is 1:\n    send \"one\"\nelse if {_x} is 2:\n    send \"two\"");
    t.section(&["else"], Section::Else, "Runs if nothing before was true.", "if {_x} is 1:\n    send \"one\"\nelse:\n    send \"something else\"");
    t.section(&["then [run]"], Section::Then, "What to do if the conditions of the `if any:` or `if all:` before are true.", "if any:\n    player is op\n    player has permission \"vip\"\nthen:\n    send \"Welcome\"");
    t.section(&["loop %number% time[s]"], Section::Times, "Repeats something. `loop-number` is the number of the round.", "loop 3 times:\n    send \"Round %loop-number%\"");
    t.section(&["(loop|for [each]) %object%[,] %object% in %objects%", "for index %object%, value %object% in %objects%", "for key %object%, value %object% in %objects%", "(loop|for [each]) (key|index) %object% and value %object% in %objects%"], Section::ForPair, "Goes through a list and puts index and value into variables.", "for {_index}, {_value} in {list::*}:\n    send \"%{_index}% = %{_value}%\"");
    t.section(&["(loop|for) [each] %object% in %objects%", "for [each] value %object% in %objects%"], Section::ForEach, "Goes through a list and puts each value into a variable.", "for each {_player} in all players:\n    heal {_player}");
    t.section(&["loop %objects%"], Section::Loop, "Goes through players, numbers, blocks or a list. Inside, `loop-value` is the current one; `loop-player`, `loop-block` and so on work too, `loop-index` is the place in a list. With loops inside each other, `loop-value-1` belongs to the outer one.", "loop all players:\n    send \"Hi %loop-player%\" to loop-player");
    t.section(&["do while <.+>"], Section::DoWhile, "Like `while`, but runs at least once.", "do while {_x} < 5:\n    add 1 to {_x}");
    t.section(&["while <.+>"], Section::While, "Repeats as long as something is true. Don't forget a way out, or a `wait`.", "while {_x} < 5:\n    add 1 to {_x}\n    wait 1 second");

    t.effect(&["(cancel|reset) [the] [command] cooldown"], "The player can use the command again at once.", "command /home:\n    cooldown: 1 minute\n    trigger:\n        if {home::%player%} is not set:\n            cancel the cooldown\n            stop\n        teleport player to {home::%player%}", |c| {
        let (name, p) = (c.ev("label")?.show(), c.ev_player()?);
        crate::script::cancel_cooldown(&name, p);
        Some(())
    });
    t.control(&["continue [this loop|[the] [current] loop]", "continue [the] %*number%(st|nd|rd|th) loop"], "Goes on with the next round of the loop.", "loop 5 times:\n    if loop-number is 3:\n        continue\n    send \"%loop-number%\"", Effect::Continue);
    t.control(
        &["(exit|stop) [a|the|this|current] loop:loop", "(exit|stop) loop:loop", "(exit|stop) %*number% (loop:loop|section|if:conditional)[s]", "(exit|stop) all all:(loop:loop|section|if:conditional)s", "(exit|stop) [a|the|this|current] (section|if:conditional)", "break"],
        "Leaves a loop or section.",
        "loop all players:\n    if loop-player is op:\n        stop loop",
        Effect::Exit,
    );
    t.control(&["(exit|stop) [[the] trigger]"], "Ends the event, command or function here.", "if player isn't op:\n    stop", Effect::Stop);
    t.control(&["return %objects%"], "Ends a function and gives a value back.", "function double(n: number) :: number:\n    return {_n} * 2", Effect::Return);
    t.control(&["wait (until|while:while) <.+> for %-timespan%", "(wait|halt) (until|while:while) <.+>"], "Waits until something is true. The time is the longest it waits.", "wait until player is on ground for 10 seconds", Effect::WaitUntil);
    t.control(&["(wait|halt) [for] %timespan%"], "Waits before it goes on. Other things go on meanwhile; an event can't be cancelled any more afterwards.", "wait 2 seconds", Effect::Wait);

    t.group("Variables");
    t.note(&["{name}"], "A global variable. It keeps its value for ever, also when the server restarts. Names can have spaces, and upper and lower case are the same.", "set {spawn} to player's location");
    t.note(&["{_name}"], "A local variable: only this event, command or function knows it, and it is gone at the end.", "set {_amount} to 5");
    t.note(&["{-name}"], "Global, but only in memory: it is gone when the server stops.", "set {-game running} to true");
    t.note(&["{name::%player%}"], "Names can contain expressions. A player in a name is saved with the unique id, so it still works after a name change.", "set {money::%player%} to 100");
    t.note(&["{list::*}"], "A list. Every value has an index: `{list::1}`, `{list::bob}`. Lists can be in lists: `{homes::%player%::*}`.", "add player to {members::*}");
    t.control(&["(add|give) %objects% to %objects%"], "Adds to a number, puts something at the end of a list, or gives items.", "add 5 to {points::%player%}", Effect::Change(Mode::Add, 1, Some(0)));
    t.control(&["increase %objects% by %objects%"], "Adds to a number.", "increase {points} by 5", Effect::Change(Mode::Add, 0, Some(1)));
    t.control(&["(give|award) %players% %objects%"], "Gives items or experience points.", "give player 5 diamonds", Effect::Change(Mode::Add, 0, Some(1)));
    t.control(&["remove (all|every) %objects% from %objects%"], "Removes everything that is the same from a list or inventory.", "remove all dirt from player's inventory", Effect::Change(Mode::RemoveAll, 1, Some(0)));
    t.control(&["(remove|subtract) %objects% from %objects%"], "Takes away from a number, a list or an inventory.", "remove 10 from {money::%player%}", Effect::Change(Mode::Remove, 1, Some(0)));
    t.control(&["(reduce|decrease) %objects% by %objects%"], "Takes away from a number.", "reduce {points} by 1", Effect::Change(Mode::Remove, 0, Some(1)));
    t.control(&["reset %objects%"], "Sets something back to normal.", "reset player's walk speed", Effect::Change(Mode::Reset, 0, None));

    // these have more meanings and come after the special ones in other files
}

fn copy(c: &mut C) -> Option<()> {
    let (from, to) = (c.expr(0)?, c.expr(1)?);
    let (Expr::Var(a), Expr::Var(b)) = (&*from, &*to) else {
        let v = c.vals(0);
        c.run.change_to(Mode::Set, &to, v, true);
        return Some(());
    };
    let indices = c.run.indices(&from);
    let vals = c.run.eval(&from);
    if !a.list || !b.list {
        c.run.change_to(Mode::Set, &to, vals, true);
        return Some(());
    }
    c.run.change_to(Mode::Delete, &to, Vals::new(), false);
    let pairs = c.run.pairs(a);
    let _ = indices;
    for (i, v) in pairs {
        c.run.set_in_list(b, &i, v);
    }
    Some(())
}
/// Which of two values comes first in a sorted list.
pub fn order(a: &Value, b: &Value) -> Ordering {
    match (a, b) {
        (Value::Text(a), Value::Text(b)) => crate::vars::natural(&a.to_lowercase(), &b.to_lowercase()),
        _ => compare(a, b).unwrap_or_else(|| crate::vars::natural(&a.show(), &b.show())),
    }
}
fn nums(v: &Vals) -> Vec<f64> {
    v.iter().filter_map(Value::num).collect()
}
fn first(a: &[Vals], n: usize) -> Option<f64> {
    a.get(n)?.first()?.num()
}

/// Some values of a list by their places. A queue loses what was taken.
fn taken(c: &mut C, slot: usize, places: impl Fn(usize) -> Vec<usize>) -> Vec<Value> {
    let v = c.vals(slot);
    let [Value::Queue(q)] = &v[..] else {
        return places(v.len()).into_iter().filter_map(|n| v.get(n).cloned()).collect();
    };
    let places = places(q.len());
    let out = places.iter().filter_map(|n| q.get(*n).cloned()).collect();
    let left = q.iter().enumerate().filter(|(n, _)| !places.contains(n)).map(|v| v.1.clone()).collect();
    if let Some(e) = c.expr(slot).filter(|_| !places.is_empty()) {
        c.run.change_to(Mode::Set, &e, [Value::Queue(left)].into_iter().collect(), true);
    }
    out
}
fn some_places(len: usize, n: usize) -> Vec<usize> {
    let mut all: Vec<usize> = (0..len).collect();
    let mut out = vec![];
    while out.len() < n && !all.is_empty() {
        out.push(all.swap_remove(host::random(0, all.len() as i64 - 1) as usize));
    }
    out
}
fn script_of(c: &mut C, slot: usize) -> Option<Option<String>> {
    // nothing was said, or the name of a file
    let Some(e) = c.expr(slot) else { return Some(None) };
    let name = c.run.one(&e)?.show().to_lowercase();
    Some(Some(name.trim_end_matches(".sk").to_owned()))
}

pub fn rows(t: &mut Table) {
    t.group("Lists");
    t.effect(&["copy %objects% [in]to %objects%"], "Copies a list with its indices.", "copy {_old::*} to {_new::*}", copy);
    t.effect(&["sort %objects% [in (down:descending|ascending) order]"], "Sorts the values of a list variable and numbers them again.", "sort {scores::*} in descending order", |c| {
        let e = c.expr(0)?;
        let mut v = c.vals(0);
        v.sort_by(order);
        if c.tag("down") {
            v.reverse();
        }
        c.run.change_to(Mode::Set, &e, v, true);
        Some(())
    });
    t.effect(&["shuffle %objects%"], "Mixes a list variable.", "shuffle {queue::*}", |c| {
        let e = c.expr(0)?;
        let mut v = c.vals(0);
        for i in (1..v.len()).rev() {
            v.swap(i, host::random(0, i as i64) as usize);
        }
        c.run.change_to(Mode::Set, &e, v, true);
        Some(())
    });
    // before `amount of %objects%`, which would count the slots
    t.group("Inventories and menus");
    t.expression(&["[the] (amount|number|count) of %items% (in|of) %inventory/player%"], NUM, Many::One, "How many of an item someone has.", "if amount of diamonds in player's inventory >= 10:\n    send \"Rich\"", |c| {
        let i = c.inventory(1)?;
        Some(c.items(0).iter().map(|w| count(&i, w)).sum::<i32>())
    });
    t.group("Lists");
    t.expression(&["[the] (amount|number|size) of %objects%", "%objects%'[s] (amount|size)"], NUM, Many::One, "How many values there are.", "send \"%size of {members::*}% members\"", |c| {
        // of one item it is how many are in the stack
        let v = c.vals(0);
        match &v[..] {
            [one @ (Value::Item(_) | Value::Slot(..))] => one.item().map_or(0.0, |i| if i.item.is_empty() { 0.0 } else { i.item.amount() as f64 }),
            [Value::Inv(i)] => i.size() as f64,
            [Value::Queue(q)] => q.len() as f64,
            v => v.len() as f64,
        }
    });
    t.expression(
        &["[(the|all [[of] the])] (indexes|indices) of %objects% in (ascending|down:descending) order", "sorted (indexes|indices) of %objects% in (ascending|down:descending) order"],
        TEXT,
        Many::Many,
        "The indices, sorted by their values: good for top lists.",
        "set {_top::*} to indices of {money::*} in descending order",
        |c| {
            let Some(e) = c.expr(0) else { return vec![] };
            let Expr::Var(v) = &*e else { return vec![] };
            let mut l = c.run.pairs(v);
            l.sort_by(|a, b| order(&a.1, &b.1));
            if c.tag("down") {
                l.reverse();
            }
            l.into_iter().map(|x| x.0).collect::<Vec<Rc<str>>>()
        },
    );
    super::handy::leaders(t);
    t.expression(&["[(the|all [[of] the])] (indexes|indices) of %objects%", "%objects%'[s] (indexes|indices)"], TEXT, Many::Many, "The indices of a list.", "loop indices of {homes::%player%::*}:\n    send loop-value", |c| {
        let e = c.expr(0);
        e.map(|e| c.run.indices(&e)).unwrap_or_default()
    });
    t.expression(&["[the] (first|last:last) element [out] of %objects%", "[the] (first|last:last) (value|item|thing|entry) (of|in) %objects%"], ANY, Many::One, "The first or last value.", "send first element of {list::*}", |c| {
        let last = c.tag("last");
        taken(c, 0, |n| if last { n.checked_sub(1).into_iter().collect() } else { (0..n.min(1)).collect() })
    })
    .like(0);
    t.expression(&["[the] (first|last:last) %number% elements [out] (of|in) %objects%"], ANY, Many::Many, "Some values from the start or end.", "loop first 10 elements of {_top::*}:\n    send loop-value", |c| {
        let (n, last) = (c.int(0).unwrap_or(0).max(0) as usize, c.tag("last"));
        taken(c, 1, |len| if last { (len.saturating_sub(n)..len).collect() } else { (0..n.min(len)).collect() })
    })
    .like(1);
    t.expression(&["[a] random element [out] (of|in) %objects%", "[a] random value [out] (of|in) %objects%"], ANY, Many::One, "One of the values by chance.", "give player random element of diamond, emerald and gold ingot", |c| {
        taken(c, 0, |n| some_places(n, 1))
    })
    .like(0);
    use crate::types;
    const KINDS: [(&str, Ty); 10] = [
        ("num", types::NUM), ("text", types::TEXT), ("color", types::COLOR), ("place", types::LOC), ("item", types::ITEM), ("block", types::BLOCK), ("player", types::PLAYER),
        ("entity", types::ENTITY), ("world", types::WORLD), ("time", types::SPAN),
    ];
    t.expression(
        &["[a] random (num:(number|integer)|text:(text|string)|color:colo[u]r|place:(location|place)|item:(item|item type)|block:block|player:player|entity:(entity|mob)|world:world|time:time[ ]span) [out] of %objects%"],
        ANY, Many::One, "One of the values of this type by chance.", "set {_color} to random color of red, green and blue",
        |c| {
            let ty = KINDS.iter().find(|k| c.tag(k.0)).map_or(ANY, |k| k.1);
            let mut all: Vec<Value> = c.vals(0).into_iter().filter(|v| v.ty().fits(ty)).collect();
            if all.is_empty() { None } else { Some(all.swap_remove(host::random(0, all.len() as i64 - 1) as usize)) }
        },
    )
    .like(0);
    t.expression(&["%number% random elements [out] (of|in) %objects%"], ANY, Many::Many, "Some different values by chance.", "set {_winners::*} to 3 random elements of all players", |c| {
        let n = c.int(0).unwrap_or(0).max(0) as usize;
        taken(c, 1, |len| some_places(len, n))
    })
    .like(1);
    t.expression(&["[the] %number%(st|nd|rd|th) [last:[to] last] element [out] (of|in) %objects%", "element %number% (of|in) %objects%"], ANY, Many::One, "One value by its place.", "send 3rd element of {_top::*}", |c| {
        let (n, last) = (c.num(0).unwrap_or(0.0) as i64, c.tag("last"));
        taken(c, 1, |len| {
            let n = if last { len as i64 + 1 - n } else { n };
            usize::try_from(n - 1).ok().into_iter().collect()
        })
    })
    .like(1);
    t.expression(&["[the] elements (from|between) %number% (to|and) %number% [out] (of|in) %objects%"], ANY, Many::Many, "A part of a list.", "loop elements from 11 to 20 of {_top::*}:\n    send loop-value", |c| {
        let (a, b) = (c.int(0).unwrap_or(1).max(1) as usize, c.int(1).unwrap_or(0).max(0) as usize);
        taken(c, 2, |len| (a - 1..b.min(len)).collect())
    })
    .like(2);
    t.expression(&["sorted %objects%"], ANY, Many::Many, "The values from small to big, or by the alphabet.", "loop sorted {names::*}:\n    send loop-value", |c| {
        let mut v = c.vals(0);
        v.sort_by(order);
        v
    })
    .like(0);
    t.expression(&["reversed %objects%"], ANY, Many::Many, "The values from the last to the first.", "loop reversed {log::*}:\n    send loop-value", |c| {
        let mut v = c.vals(0);
        v.reverse();
        v
    })
    .like(0);
    t.expression(&["shuffled %objects%"], ANY, Many::Many, "The values in random order.", "set {_order::*} to shuffled all players", |c| {
        let mut v = c.vals(0);
        for i in (1..v.len()).rev() {
            v.swap(i, host::random(0, i as i64) as usize);
        }
        v
    })
    .like(0);
    t.expression(&["(unique|distinct) %objects%"], ANY, Many::Many, "Every value only once.", "set {_x::*} to unique {_x::*}", |c| {
        let mut out: Vec<Value> = vec![];
        for v in c.vals(0) {
            if !out.iter().any(|o| equal(o, &v) == Some(true)) {
                out.push(v);
            }
        }
        out
    })
    .like(0);
    t.expression(&["%objects% (except|excluding|not including) %objects%"], ANY, Many::Many, "All values without some.", "send \"Hi\" to all players except player", |c| {
        let not = c.vals(1);
        c.vals(0).into_iter().filter(|v| !not.iter().any(|n| equal(v, n) == Some(true))).collect::<Vec<_>>()
    })
    .like(0);
    t.note(&["%objects% where [<condition>]"], "Only the values that fit. `input` is the value that is looked at.", "send \"Hi\" to (all players where [input is sneaking])");
    t.note(&["%objects% (transformed using|transformed with) [<value>]"], "Every value becomes something else. `input` is the value, `input index` its place in the list.", "set {_double::*} to {_x::*} transformed using [input * 2]");
    t.note(&["%objects% (reduced with|reduced to|reduced by) [<value>]"], "Makes one value out of a list. `reduced value` is what came out so far, `input` the next value.", "set {_sum} to {_x::*} reduced with [reduced value + input]");
    t.note(&["transform %objects% (using|with) <value>"], "Changes every value of a list variable; the indices stay.", "transform {prices::*} using input * 1.1");
    t.note(&["filter %objects% to match [(any|all)]:"], "Keeps only the values in a list variable that fit the conditions below.", "filter {_x::*} to match all:\n    input is a number\n    input > 5");
    t.note(&["sort %objects% [in (ascending|descending) order] (by|based on) <value>"], "Sorts a list variable by something else than the values themselves.", "sort {_players::*} in descending order by {kills::%input%}");
    t.expression(&["[the] [(first|last:last|all:all)] ind(ex|all:ices) of [the] value %objects% in %~objects%"], TEXT, Many::Unknown, "Where a value is in a list.", "send \"%all indices of the value 5 in {list::*}%\"", |c| {
        let what = c.vals(0);
        let Some(e) = c.expr(1) else { return vec![] };
        let mut found: Vec<_> = c.run.pairs_of(&e).into_iter().filter(|v| what.iter().any(|w| equal(w, &v.1) == Some(true))).map(|v| v.0).collect();
        if c.tag("last") {
            found = found.pop().into_iter().collect();
        } else if !c.tag("all") {
            found.truncate(1);
        }
        found
    });
    t.expression(&["[the] recursive (size|amount|number) of %objects%"], NUM, Many::One, "How many values a list has, together with those in the lists inside it.", "send \"%recursive size of {homes::*}%\"", |c| {
        let e = c.expr(0)?;
        Some(c.run.deep_size(&e) as f64)
    });
    t.expression(&["alphabetically sorted %objects%"], ANY, Many::Many, "Sorted by the alphabet.", "loop alphabetically sorted {names::*}:\n    send loop-value", |c| {
        let mut v = c.vals(0);
        v.sort_by(|a, b| crate::vars::natural(&a.show().to_lowercase(), &b.show().to_lowercase()));
        v
    });
    t.expression(&["[the] (inverse|opposite)[s] of %booleans%"], BOOL, Many::As(0), "Yes becomes no.", "set {pvp} to the inverse of {pvp}", |c| c.vals(0).iter().filter_map(|v| if let Value::Bool(b) = v { Some(!b) } else { None }).collect::<Vec<_>>());
    t.note(&["%objects% ? %objects%", "%objects% otherwise %objects%"], "The second is used if the first isn't set.", "send \"%{nick::%player%} ? player%\"");
    t.note(&["%objects% if <condition> else %objects%"], "One of two values.", "send \"on\" if {pvp} is true else \"off\"");
    t.note(&["whether <condition>"], "A condition as true or false.", "set {_sneaks} to whether player is sneaking");
    t.expression(&["(any [one]|one) of [the] %objects%"], ANY, Many::Many, "For conditions: one of them is enough.", "if any of {_x::*} is 5:\n    send \"yes\"", |c| c.vals(0)).like(0);

    t.group("Queues and functions by name");
    t.expression(&["[a] [new] queue [(of|with) %-objects%]"], QUEUE, Many::One, "A list in one value. What you ask for with `first element of`, `last 3 elements of` and so on is taken out of it. Good for things to do one after another.", "set {jobs} to a new queue of \"stone\" and \"iron\"\nadd \"gold\" to {jobs}\nsend \"%first element of {jobs}%\"", |c| Value::Queue(c.vals(0).into_vec().into()));
    t.expression(&["[the] (start|end:end) of %queue%"], ANY, Many::One, "The first or last value of a queue. Reading takes it out, `add` puts something there.", "add \"first of all\" to the start of {jobs}\nsend \"%end of {jobs}%\"", |c| {
        let end = c.tag("end");
        taken(c, 0, |n| if end { n.checked_sub(1).into_iter().collect() } else { (0..n.min(1)).collect() })
    })
    .changed(ANY, |c, mode, new| {
        let Some(Value::Queue(q)) = c.one(0) else { return };
        let (mut q, end) = (q.to_vec(), c.tag("end"));
        if !matches!(mode, Mode::Add) && !q.is_empty() {
            let at = if end { q.len() - 1 } else { 0 };
            if matches!(mode, Mode::Set | Mode::Delete | Mode::Reset) || new.iter().any(|n| equal(n, &q[at]) == Some(true)) {
                q.remove(at);
            }
        }
        if matches!(mode, Mode::Add | Mode::Set) {
            let at = if end { q.len() } else { 0 };
            q.splice(at..at, new.iter().cloned());
        }
        if let Some(e) = c.expr(0) {
            c.run.change_to(Mode::Set, &e, [Value::Queue(q.into())].into_iter().collect(), true);
        }
    });
    t.expression(&["(de|un)queued %queue%", "unrolled %queue%"], ANY, Many::Many, "All values of a queue as a list; they stay in the queue.", "loop unrolled {jobs}:\n    send \"%loop-value%\"", |c| if let Some(Value::Queue(q)) = c.one(0) { q.to_vec() } else { vec![] });
    t.expression(
        &["[(the|a)] function [named] %text% [(in|from) %-script%]", "[the] functions [named] %texts% [(in|from) %-script%]", "[(all [[of] the]|the)] functions (in|from) %script%"],
        FUNC,
        Many::Many,
        "Functions as values, to run them later with `run`. Without that name it is not set.",
        "set {_f} to the function named \"max\"\nset {_x} to result of {_f} with arguments 5 and 7",
        |c| {
            let all = c.pattern() == 2;
            let Some(file) = script_of(c, if all { 0 } else { 1 }) else { return vec![] };
            let fits = |s: &str| file.as_ref().is_none_or(|f| s.to_lowercase().trim_end_matches(".sk") == *f);
            if all {
                let list = crate::script::scripts();
                return list.iter().filter(|s| fits(&s.name)).flat_map(|s| &s.functions).map(|f| Value::Function(f.name.clone())).collect();
            }
            let find = |n: &Rc<str>| match crate::script::function(n) {
                Some(f) => fits(&f.script).then(|| Value::Function(f.name.clone())),
                None => Table::all().functions.iter().find(|f| f.name.eq_ignore_ascii_case(n) && file.is_none()).map(|f| Value::Function(f.name.into())),
            };
            c.texts(0).iter().filter_map(find).collect()
        },
    )
    .many = Many::As(0);
    t.effect(&["(run|execute) %function% [with arg[ument][s] %-objects%]"], "Runs a function that was found by its name. Values joined with `and` are one argument each.", "run function named \"reward\" with arguments player and 5", |c| {
        let Some(Value::Function(f)) = c.one(0) else { return };
        let args = c.expr(1);
        crate::run::call_by_name(c.run, &f, args.as_deref());
    });
    t.expression(&["[the] result[s] of [(running|executing)] %function% [with arg[ument][s] %-objects%]"], ANY, Many::Unknown, "Runs a function that was found by its name and gives what it returns.", "send \"%result of function named \"min\" with arguments 3 and 2%\"", |c| {
        let Some(Value::Function(f)) = c.one(0) else { return Vals::new() };
        let args = c.expr(1);
        crate::run::call_by_name(c.run, &f, args.as_deref())
    });

    t.group("Numbers and chance");
    t.note(&["%number% + %number%", "%number% - %number%", "%number% * %number%", "%number% / %number%", "%number% ^ %number%", "(...)"], "Calculating, also with times, dates and vectors. `+` joins texts.", "set {_x} to (5 + 3) * 2");
    t.condition(&["chance of %number%(percent:\\%|percent: percent|) [fail:(fails|failed)]"], "True by luck, in so many of 100 cases. Without % the number is from 0 to 1.", "chance of 20%:\n    give player diamond", |c| {
        let n = c.num(0).unwrap_or(0.0) / if c.tag("percent") { 100.0 } else { 1.0 };
        (host::random_f64() < n) != c.tag("fail")
    });
    t.expression(&["[a] random (int:integer|number) [(from|between)] %number% (to|and) %number%"], NUM, Many::One, "A number by chance, both ends included.", "set {_dice} to random integer between 1 and 6", |c| {
        let (a, b) = (c.num(0)?, c.num(1)?);
        let (a, b) = (a.min(b), a.max(b));
        Some(if c.tag("int") { host::random(a.ceil() as i64, b.floor() as i64) as f64 } else { a + host::random_f64() * (b - a) })
    });
    t.expression(&["%number% random (int:integer|number)s (from|between) %number% (to|and) %number%"], NUM, Many::Many, "Several numbers by chance.", "set {_lotto::*} to 6 random integers between 1 and 49", |c| {
        let (n, Some(a), Some(b)) = (c.int(0).unwrap_or(0).clamp(0, 10_000), c.num(1), c.num(2)) else { return vec![] };
        let (a, b) = (a.min(b), a.max(b));
        (0..n).map(|_| if c.tag("int") { host::random(a.ceil() as i64, b.floor() as i64) as f64 } else { a + host::random_f64() * (b - a) }).collect::<Vec<_>>()
    });
    t.expression(&["%number% degree[s]", "%number% rad:radian[s]"], NUM, Many::One, "An angle. Everything here counts in degrees.", "set yaw of player to 90 degrees", |c| c.num(0).map(|n| if c.tag("rad") { n.to_degrees() } else { n }));
    t.expression(&["[(all [[of] the]|the)] [an:alphanumeric] characters (between|from) %text% (and|to) %text%"], TEXT, Many::Many, "All letters from one to another.", "loop characters from \"a\" to \"f\":\n    send loop-value", |c| {
        let end = |s: Option<Rc<str>>| s.and_then(|s| s.chars().next()).map(|c| c as u32);
        let (Some(a), Some(b)) = (end(c.text(0)), end(c.text(1))) else { return vec![] };
        let mut all: Vec<Rc<str>> = (a.min(b)..=a.max(b)).take(5000).filter_map(char::from_u32).filter(|ch| !c.tag("an") || ch.is_ascii_alphanumeric()).map(|ch| ch.to_string().into()).collect();
        if a > b {
            all.reverse();
        }
        all
    });
    t.expression(&["[(all [[of] the]|the)] (numbers|integers|dec:decimals) (between|from) %number% (and|to) %number%"], NUM, Many::Many, "All whole numbers from one to another.", "loop integers from 1 to 10:\n    send \"%loop-value%\"", |c| {
        let (Some(a), Some(b)) = (c.num(0), c.num(1)) else { return vec![] };
        let (low, high) = (a.min(b).ceil(), a.max(b));
        // more than anyone can loop
        let n = ((high - low).floor() as i64 + 1).clamp(0, 1_000_000);
        let list = (0..n).map(|i| low + i as f64);
        if a > b { list.rev().collect::<Vec<_>>() } else { list.collect() }
    });
    t.expression(&["[the] difference (between|of) %object% and %object%"], ANY, Many::One, "How far two numbers, times or dates are apart.", "set {_d} to difference between {a} and 5", |c| {
        let (a, b) = (c.one(0)?, c.one(1)?);
        match value::arithmetic('-', &a, &b)? {
            Value::Num(n) => Some(Value::Num(n.abs())),
            Value::Span(0) => value::arithmetic('-', &b, &a),
            v => Some(v),
        }
    });
    t.expression(&["%number%(\\%| percent) of %numbers%"], NUM, Many::As(1), "A part of a number.", "set {_tax} to 10% of {_price}", |c| {
        let p = c.num(0).unwrap_or(0.0);
        nums(&c.vals(1)).into_iter().map(|n| n * p / 100.0).collect::<Vec<_>>()
    });
    t.expression(&["%numbers% (mod|modulo) %number%"], NUM, Many::As(0), "What is left after dividing.", "if {_n} mod 2 is 0:\n    send \"even\"", |c| {
        let m = c.num(1).unwrap_or(1.0);
        nums(&c.vals(0)).into_iter().map(|n| if m == 0.0 { 0.0 } else { n.rem_euclid(m) }).collect::<Vec<_>>()
    });
    t.expression(&["[a|the] (down:round[ed] down|up:round[ed] up|round[ed]) %numbers%", "%numbers% (down:round[ed] down|up:round[ed] up|round[ed])"], NUM, Many::As(0), "Makes whole numbers.", "send \"%rounded down 5.7%\"", |c| {
        let (down, up) = (c.tag("down"), c.tag("up"));
        let f = |n: f64| if down { n.floor() } else if up { n.ceil() } else { (n + 0.5).floor() };
        let v = c.run.eval(&c.expr(0)?.clone());
        Some(nums(&v).into_iter().map(|n| Value::Num(f(n))).collect::<Vals>())
    });
    t.check(&["%numbers% {is} [evenly] divisible by %number% [with [a] tolerance [of] %-number%]", "%numbers% {can} be [evenly] divided by %number% [with [a] tolerance [of] %-number%]"], "Can it be divided without a rest?", "if {_n} is divisible by 5:\n    send \"yes\"", |v, c| {
        let (d, most) = (c.num(1).unwrap_or(0.0), c.num(2).unwrap_or(1e-9).abs());
        v.num().is_some_and(|n| d != 0.0 && (n / d - (n / d).round()).abs() <= most)
    });

    t.group("Time and dates");
    t.expression(&["now", "[the] current (date|time)"], DATE, Many::One, "The real date and time.", "set {last seen::%player%} to now", |_| Value::Date(host::unix_ms()));
    t.expression(&["%timespan% (ago|in the past|before [the] [date] %-date%)"], DATE, Many::One, "A date in the past.", "set {_yesterday} to 1 day ago", |c| {
        let from = if let Some(Value::Date(d)) = c.one(1) { d } else { host::unix_ms() };
        c.span(0).map(|s| Value::Date(from - s))
    });
    t.expression(&["%timespan% (later|from now|in the future|(from|after) [the] [date] %-date%)"], DATE, Many::One, "A date in the future.", "set {_tomorrow} to 1 day from now", |c| {
        let from = if let Some(Value::Date(d)) = c.one(1) { d } else { host::unix_ms() };
        c.span(0).map(|s| Value::Date(from.saturating_add(s)))
    });
    t.expression(&["[the] time since %dates%"], SPAN, Many::As(0), "How long something is ago.", "send \"Last seen %time since {last seen::%player%}% ago\"", |c| {
        c.vals(0).iter().filter_map(|v| if let Value::Date(d) = v { Some(Value::Span((host::unix_ms() - d).max(0))) } else { None }).collect::<Vals>()
    });
    t.expression(&["[the] (time [remaining]|remaining time) until %dates%"], SPAN, Many::As(0), "How long it takes until then.", "send \"%time until {event}% left\"", |c| {
        c.vals(0).iter().filter_map(|v| if let Value::Date(d) = v { Some(Value::Span((d - host::unix_ms()).max(0))) } else { None }).collect::<Vals>()
    });
    t.expression(&["%dates% formatted [human-readable] [(with|as) %-text%]", "[human-readable] formatted %dates% [(with|as) %-text%]"], TEXT, Many::As(0), "A date as text. y year, M month, d day, H hour, m minute, s second.", "send now formatted as \"dd.MM.yyyy HH:mm\"", |c| {
        let how = c.text(1).unwrap_or_else(|| "yyyy-MM-dd HH:mm:ss".into());
        c.vals(0).iter().filter_map(|v| if let Value::Date(d) = v { Some(value::format_date(*d, &how)) } else { None }).collect::<Vec<_>>()
    });
    t.expression(&["[the] (unix timestamp|unix time) of %dates%", "%dates%'[s] unix (timestamp|time)"], NUM, Many::As(0), "Seconds since 1970.", "set {_t} to unix timestamp of now", |c| {
        c.vals(0).iter().filter_map(|v| if let Value::Date(d) = v { Some(*d as f64 / 1000.0) } else { None }).collect::<Vec<_>>()
    });
    t.expression(&["[the] unix date of %numbers%"], DATE, Many::As(0), "A date from the seconds since 1970.", "set {_d} to unix date of 1700000000", |c| nums(&c.vals(0)).into_iter().map(|n| Value::Date((n * 1000.0) as i64)).collect::<Vec<_>>());
    t.expression(
        &["[the] (ticks|sec:seconds|min:minutes|hour:hours|day:days|week:weeks|month:months|year:years) (of|in) %timespans%", "%timespans%'[s] (ticks|sec:seconds|min:minutes|hour:hours|day:days|week:weeks|month:months|year:years)"],
        NUM,
        Many::As(0),
        "A time as a number.",
        "set {_s} to seconds of {_time}",
        |c| {
            let unit = [("sec", 1e3), ("min", 6e4), ("hour", 3.6e6), ("day", 8.64e7), ("week", 6.048e8), ("month", 2.592e9), ("year", 3.1536e10)].iter().find(|u| c.tag(u.0)).map_or(50.0, |u| u.1);
            c.vals(0).iter().filter_map(|v| if let Value::Span(s) = v { Some(*s as f64 / unit) } else { None }).collect::<Vec<_>>()
        },
    );
    t.expression(&["%number% (tick|sec:second|min:minute|hour:hour|day:day|week:week)[s]"], SPAN, Many::One, "A time made from a number.", "wait {_n} seconds", |c| {
        let unit = [("sec", 1e3), ("min", 6e4), ("hour", 3.6e6), ("day", 8.64e7), ("week", 6.048e8)].iter().find(|u| c.tag(u.0)).map_or(50.0, |u| u.1);
        c.num(0).filter(|n| n.is_finite()).map(|n| Value::Span((n * unit).clamp(0.0, 9e15) as i64))
    });
    t.condition(&["%date% (was|were) more than %timespan% [ago]", "%date% (was|were) (at least|less:less than) %timespan% [ago]"], "Was it long ago?", "if {last seen::%player%} was more than 1 day ago:\n    send \"Welcome back\"", |c| {
        let (Some(Value::Date(d)), Some(s)) = (c.one(0), c.span(1)) else { return false };
        let passed = host::unix_ms() - d;
        if c.tag("less") { passed < s } else { passed >= s }
    });
    t.condition(&["%dates% {is} in the (past|future:future)", "%dates% {has} passed"], "Is a date over?", "if {event} is in the past:\n    send \"It is over\"", |c| {
        let now = host::unix_ms();
        let v = c.vals(0);
        !v.is_empty() && v.iter().all(|v| if let Value::Date(d) = v { (*d > now) == c.tag("future") } else { false })
    });
}

/// How two values compare in a condition.
#[derive(Clone, Copy, PartialEq)]
enum Is {
    Equal,
    Greater,
    GreaterEqual,
    Less,
    LessEqual,
}
fn holds(is: Is, a: &[Value], b: &[Value]) -> bool {
    a.iter().any(|a| {
        b.iter().any(|b| match is {
            Is::Equal => equal(a, b) == Some(true),
            _ => compare(a, b).is_some_and(|o| match is {
                Is::Greater => o == Ordering::Greater,
                Is::GreaterEqual => o != Ordering::Less,
                Is::Less => o == Ordering::Less,
                _ => o != Ordering::Greater,
            }),
        })
    })
}
fn compares(c: &mut C, is: Is) -> bool {
    let not = c.tag("not");
    let any_of = |e: Option<Rc<Expr>>| matches!(e.as_deref(), Some(Expr::Call(d, _)) if d.row.patterns[0].source.starts_with("(any [one]"));
    let (mut or_a, mut or_b) = (c.is_or(0) || any_of(c.expr(0)), c.is_or(1) || any_of(c.expr(1)));
    // "is neither a nor b"
    let neither = c.tag("neither");
    if neither {
        (or_a, or_b) = (or_a, true);
    }
    let (a, b) = (c.meanings(0), c.meanings(1));
    let lists = |c: &C, n: usize| c.expr(n).is_some_and(|e| crate::parse::is_many(&e));
    if a.is_empty() || b.is_empty() {
        // something unset is never the same as something set
        return neither;
    }
    let ok = if !or_a && !or_b && lists(c, 0) && lists(c, 1) && is == Is::Equal {
        a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| holds(is, a, b))
    } else {
        let one = |a: &Vals| {
            let mut f = |b: &Vals| holds(is, a, b);
            if or_b { b.iter().any(&mut f) } else { b.iter().all(&mut f) }
        };
        // "a and b are not x": neither of them is
        if not && !or_a && a.len() > 1 { a.iter().any(one) } else if or_a { a.iter().any(one) } else { a.iter().all(one) }
    };
    ok != neither
}

/// Rows that fit almost everything and so are tried last.
pub fn last(t: &mut Table) {
    t.group("Variables");
    // `set blocks between ... to stone` in one go is faster than block by block
    t.control(&["set %objects% to %objects%"], "Changes a variable or something else that can be changed.", "set {money::%player%} to 100", Effect::Change(Mode::Set, 0, Some(1)));
    t.control(&["(delete|clear) %objects%"], "Deletes a variable, a list, a mob or a block, or empties an inventory.", "delete {homes::%player%::*}", Effect::Change(Mode::Delete, 0, None));
    t.group("If, loops and waiting");
    t.control(&["<.+> if <.+>"], "Does something only if a condition is true.", "give player diamond if player is op", Effect::DoIf);

    t.group("Comparing");
    t.condition(&["%objects% (exist[s]|(is|are) set)", "%objects% not:(do[es](n't| not) exist|(is|are)(n't| not) set)"], "Does it have a value?", "if {home::%player%} is set:\n    teleport player to {home::%player%}", |c| match c.expr(0).as_deref() {
        Some(Expr::Var(v)) if v.list => c.run.has_list(v),
        _ => c.vals(0).iter().any(|v| match v {
            Value::Slot(i, n) => i.get(*n).is_some_and(|i| !i.is_empty()),
            Value::Entity(e) => e.exists(),
            _ => true,
        }),
    });
    t.check(&["%objects% {is} empty"], "Is nothing in it? For lists, texts, inventories and slots.", "if player's tool is empty:\n    send \"Your hand is empty\"", |v, _| match v {
        Value::Text(t) => t.is_empty(),
        Value::Inv(i) => i.filled().is_empty(),
        Value::Queue(q) => q.is_empty(),
        v => v.item().is_some_and(|i| i.item.is_empty() || i.id() == "air"),
    });
    t.condition(&["%objects% ((contain|have|include)[s]|has) %objects%", "%objects% not:(doesn't|does not|don't|do not) (contain|have|include) %objects%"], "Is something in a list, a text or an inventory?", "if {members::*} contains player:\n    send \"You are a member\"", |c| {
        let what = c.meanings(1);
        let or = c.is_or(1);
        let inside = c.vals(0);
        let list = c.expr(0).is_some_and(|e| crate::parse::is_many(&e));
        let has = |w: &Vals| {
            inside.iter().any(|i| match i {
                Value::Inv(inv) => w.iter().filter_map(Value::item).any(|w| count(inv, &w) >= w.item.amount().max(1)),
                Value::Player(p) if !list && w.iter().any(|w| w.item().is_some()) => w.iter().filter_map(Value::item).any(|w| count(&value::Inv::Player(*p), &w) >= w.item.amount().max(1)),
                Value::Block(world, p, _) if w.iter().any(|w| w.item().is_some()) && !w.iter().any(|w| matches!(w, Value::Block(..))) => {
                    let inv = world.block(*p).container().map(value::Inv::World);
                    inv.is_some_and(|inv| w.iter().filter_map(Value::item).any(|w| count(&inv, &w) >= w.item.amount().max(1)))
                }
                Value::Queue(q) => q.iter().any(|i| w.iter().any(|w| equal(i, w) == Some(true))),
                Value::Text(t) if !list => w.iter().any(|w| t.to_lowercase().contains(&w.show().to_lowercase())),
                i => w.iter().any(|w| equal(i, w) == Some(true)),
            })
        };
        !what.is_empty() && if or { what.iter().any(has) } else { what.iter().all(has) }
    });
    t.condition(&["[the] damage (was|is|not:(wasn't|was not|isn't|is not)) (caused by|done by) %damage causes%"], "Where the damage came from.", "on damage:\n    if damage was caused by fall:\n        cancel event", |c| {
        let Some(have) = c.ev("damage cause") else { return false };
        c.vals(0).iter().any(|w| equal(w, &have) == Some(true))
    });
    t.check(&["%objects% {is} (a|an) (number|text:text|text:string|player:player|item:item|block:block|location:location|entity:entity|boolean:boolean)"], "What kind of value is it?", "if {_x} is a number:\n    add 1 to {_x}", |v, c| {
        let kinds = [("text", TEXT), ("player", PLAYER), ("item", ITEM), ("block", BLOCK), ("location", LOC), ("entity", ENTITY | PLAYER), ("boolean", BOOL)];
        v.ty().has(kinds.iter().find(|k| c.tag(k.0)).map_or(NUM, |k| k.1))
    });
    t.condition(&["%objects% {is} between %object% and %object%", "%objects% (is|are) not between %object% and %object%"], "Is a number, date or time in a range?", "if player's y-coordinate is between 50 and 60:\n    send \"Good place to mine\"", |c| {
        let (Some(a), Some(b)) = (c.one(1), c.one(2)) else { return false };
        let (a, b) = if compare(&a, &b) == Some(Ordering::Greater) { (b, a) } else { (a, b) };
        let v = c.vals(0);
        let inside = !v.is_empty() && v.iter().all(|v| compare(v, &a).is_some_and(|o| o != Ordering::Less) && compare(v, &b).is_some_and(|o| o != Ordering::Greater));
        if c.pattern() == 1 { !inside } else { inside }
    });
    const GREATER: &[&str] = &[
        "%objects% [(is|are)] ((greater|more|higher|bigger|larger|above|later) than|above|after|older than) %objects%",
        "%objects% not:(isn't|is not|aren't|are not) ((greater|more|higher|bigger|larger|above) than|above|after) %objects%",
        "%objects%[ ]\\>[ ]%objects%",
    ];
    const LESS: &[&str] = &[
        "%objects% [(is|are)] ((less|lower|smaller|fewer|earlier) than|below|before|younger than) %objects%",
        "%objects% not:(isn't|is not|aren't|are not) ((less|lower|smaller|fewer) than|below|before) %objects%",
        "%objects%[ ]\\<[ ]%objects%",
    ];
    t.condition(&["%objects% [(is|are)] ((greater|more|higher|bigger|larger) than or (equal to|the same as)|at least|above or equal to) %objects%", "%objects%[ ]\\>=[ ]%objects%"], "At least as big.", "if {money::%player%} >= 100:\n    send \"Rich\"", |c| compares(c, Is::GreaterEqual));
    t.condition(&["%objects% [(is|are)] ((less|lower|smaller) than or (equal to|the same as)|at most|below or equal to) %objects%", "%objects%[ ]\\<=[ ]%objects%"], "At most as big.", "if player's health <= 5:\n    send \"Careful\"", |c| compares(c, Is::LessEqual));
    t.condition(GREATER, "Is it bigger?", "if {_x} is greater than 10:\n    send \"big\"", |c| compares(c, Is::Greater));
    t.condition(LESS, "Is it smaller?", "if {_x} < 10:\n    send \"small\"", |c| compares(c, Is::Less));
    t.condition(
        &[
            "%objects% (is|are) neither:neither [equal to] %objects%",
            "%objects% not:(isn't|is not|aren't|are not|was not|wasn't) [equal to|the same as|one of] %objects%",
            "%objects% (is|are|was|were|will be) [equal to|the same as|one of] %objects%",
            "%objects%[ ]not:!=[ ]%objects%",
            "%objects%[ ](==|=)[ ]%objects%",
        ],
        "Are they the same? Upper and lower case don't matter. With `or` one of them is enough.",
        "if player's gamemode is creative or spectator:\n    send \"You can fly\"",
        |c| compares(c, Is::Equal),
    );

    functions(t);
}
/// How many fitting items are in there.
pub fn count(inv: &value::Inv, what: &value::ItemValue) -> i32 {
    match inv {
        value::Inv::Player(p) => p.items().iter().filter(|(_, i)| what.matches(i)).map(|(_, i)| i.amount()).sum(),
        inv => inv.filled().iter().filter(|(_, i)| what.matches(i)).map(|(_, i)| i.amount()).sum(),
    }
}

fn functions(t: &mut Table) {
    t.group("Functions that are always there");
    fn one(t: &mut Table, name: &'static str, doc: &'static str, example: &'static str, f: fn(f64) -> f64) {
        t.function(name, "n: number", "number", doc, example, move |a: &[Vals]| first(a, 0).map(f));
    }
    t.function("round", "n: number, d: number = 0", "number", "Rounds; d is the number of decimals.", "round(5.678, 1)", |a| {
        let p = 10f64.powf(first(a, 1).unwrap_or(0.0).clamp(-15.0, 15.0));
        first(a, 0).map(|n| (n * p + 0.5).floor() / p)
    });
    one(t, "floor", "The next whole number below.", "floor(5.7)", f64::floor);
    one(t, "ceil", "The next whole number above.", "ceil(5.2)", f64::ceil);
    one(t, "ceiling", "The same as ceil.", "ceiling(5.2)", f64::ceil);
    one(t, "abs", "Without the minus.", "abs(-5)", f64::abs);
    one(t, "sqrt", "Square root.", "sqrt(16)", f64::sqrt);
    one(t, "exp", "e to the power of n.", "exp(1)", f64::exp);
    one(t, "ln", "Natural logarithm.", "ln(10)", f64::ln);
    one(t, "sin", "Sine of degrees.", "sin(90)", |n| n.to_radians().sin());
    one(t, "cos", "Cosine of degrees.", "cos(90)", |n| n.to_radians().cos());
    one(t, "tan", "Tangent of degrees.", "tan(45)", |n| n.to_radians().tan());
    one(t, "asin", "Arc sine in degrees.", "asin(1)", |n| n.asin().to_degrees());
    one(t, "acos", "Arc cosine in degrees.", "acos(0)", |n| n.acos().to_degrees());
    one(t, "atan", "Arc tangent in degrees.", "atan(1)", |n| n.atan().to_degrees());
    t.function("atan2", "y: number, x: number", "number", "Angle of a point in degrees.", "atan2(1, 1)", |a| Some(first(a, 0)?.atan2(first(a, 1)?).to_degrees()));
    t.function("log", "n: number, base: number = 10", "number", "Logarithm.", "log(100)", |a| Some(first(a, 0)?.log(first(a, 1)?)));
    t.function("mod", "a: number, b: number", "number", "What is left after dividing.", "mod(7, 3)", |a| {
        let (a, b) = (first(a, 0)?, first(a, 1)?);
        (b != 0.0).then(|| a.rem_euclid(b))
    });
    t.function("max", "values: numbers", "number", "The biggest.", "max(1, 5, 3)", |a| nums(&a[0]).into_iter().reduce(f64::max));
    t.function("min", "values: numbers", "number", "The smallest.", "min(1, 5, 3)", |a| nums(&a[0]).into_iter().reduce(f64::min));
    t.function("sum", "values: numbers", "number", "All together.", "sum({points::*})", |a| nums(&a[0]).into_iter().sum::<f64>());
    t.function("product", "values: numbers", "number", "All multiplied.", "product(2, 3, 4)", |a| nums(&a[0]).into_iter().product::<f64>());
    t.function("average", "values: numbers", "number", "The middle of all values.", "average({ratings::*})", |a| {
        let n = nums(&a[0]);
        (!n.is_empty()).then(|| n.iter().sum::<f64>() / n.len() as f64)
    });
    t.function("median", "values: numbers", "number", "The value in the middle of the sorted list.", "median(1, 2, 100)", |a| {
        let mut n = nums(&a[0]);
        n.sort_by(f64::total_cmp);
        let half = n.len() / 2;
        match n.len() {
            0 => None,
            l if l % 2 == 1 => Some(n[half]),
            _ => Some((n[half - 1] + n[half]) / 2.0),
        }
    });
    t.function("clamp", "n: number, min: number, max: number", "number", "Keeps a number between two others.", "clamp({_x}, 0, 20)", |a| {
        let (n, a, b) = (first(a, 0)?, first(a, 1)?, first(a, 2)?);
        Some(n.max(a.min(b)).min(a.max(b)))
    });
    t.function("factorial", "n: number", "number", "1 * 2 * ... * n.", "factorial(5)", |a| {
        let n = first(a, 0)?;
        (0.0..=170.0).contains(&n).then(|| (1..=n as u32).map(f64::from).product::<f64>())
    });
    t.function("isNaN", "n: number", "boolean", "Isn't it a real number, as after dividing 0 by 0?", "isNaN(0 / 0)", |a| first(a, 0).is_some_and(f64::is_nan));
    t.function("vector", "x: number, y: number, z: number", "vector", "A vector.", "vector(0, 1, 0)", |a| Some(Pos::new(first(a, 0)?, first(a, 1)?, first(a, 2)?)));
    t.function("location", "x: number, y: number, z: number, world: world = world \"world\", yaw: number = 0, pitch: number = 0", "location", "A place.", "location(0, 100, 0, world \"world_nether\")", |a| {
        let Some(Value::World(w)) = a.get(3)?.first() else { return None };
        Some(gourd_plugin::Location { world: *w, pos: Pos::new(first(a, 0)?, first(a, 1)?, first(a, 2)?), yaw: first(a, 4)? as f32, pitch: first(a, 5)? as f32 })
    });
    t.function("world", "name: text", "world", "A world by its name.", "world(\"world_nether\")", |a| value::world(&a[0].first()?.show()));
    t.function("date", "year: number, month: number, day: number, hour: number = 0, minute: number = 0, second: number = 0", "date", "A date.", "date(2030, 1, 1)", |a| {
        let n = |i: usize| first(a, i).map(|n| n as i64);
        let (y, m, d) = (n(0)?.clamp(-9999, 9999), n(1)?, n(2)?);
        let (y, m) = (y + (m - 1).div_euclid(12), (m - 1).rem_euclid(12) + 1);
        let y2 = if m <= 2 { y - 1 } else { y };
        let era = y2.div_euclid(400);
        let yoe = y2.rem_euclid(400);
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
        let s = days * 86400 + n(3)? * 3600 + n(4)? * 60 + n(5)? - (value::TIME_ZONE.get() * 3600.0) as i64;
        Some(Value::Date(s.saturating_mul(1000)))
    });
    t.function("rgb", "red: number, green: number, blue: number", "color", "A colour.", "rgb(255, 128, 0)", |a| {
        let n = |i| first(a, i).map(|n| n.clamp(0.0, 255.0) as u32);
        Some(Value::Color(n(0)? << 16 | n(1)? << 8 | n(2)?))
    });
    t.function("calcExperience", "level: number", "number", "How much experience is needed for a level.", "calcExperience(30)", |a| {
        let l = first(a, 0)?;
        Some(if l <= 16.0 { l * l + 6.0 * l } else if l <= 31.0 { 2.5 * l * l - 40.5 * l + 360.0 } else { 4.5 * l * l - 162.5 * l + 2220.0 })
    });
    t.function("player", "name: text", "player", "Someone online by name.", "player(\"Notch\")", |a| crate::server::find_player(&a[0].first()?.show()));
    t.function("offlineplayer", "name: text", "player", "Someone by name who was here before.", "offlineplayer(\"Notch\")", |a| {
        let n = a[0].first()?.show();
        crate::server::find_player(&n).or_else(|| value::known_player(&n))
    });
    t.function("concat", "values: objects", "text", "Puts everything together as one text.", "concat(\"a\", 5)", |a| a[0].iter().map(|v| v.show().to_string()).collect::<String>());
    t.function("formatNumber", "n: number, decimals: number = 0", "text", "A number with commas.", "formatNumber(1234567)", |a| {
        let n = first(a, 0)?;
        let s = format!("{:.*}", first(a, 1)?.clamp(0.0, 10.0) as usize, n.abs());
        let (whole, rest) = s.split_once('.').map_or((s.as_str(), String::new()), |(w, r)| (w, format!(".{r}")));
        let mut out = String::new();
        for (i, d) in whole.chars().enumerate() {
            if i > 0 && (whole.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(d);
        }
        Some(format!("{}{out}{rest}", if n < 0.0 { "-" } else { "" }))
    });
    let _ = ty_of;
}
