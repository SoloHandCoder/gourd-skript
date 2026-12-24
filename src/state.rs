//! What Gourd doesn't tell or keep: side boards by line, both halves of the tab list, vanished players and so on.
use crate::text::out;
use gourd_plugin::Player;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

#[derive(Default, Clone)]
pub struct Board {
    title: Option<Rc<str>>,
    /// Text by its number; how they are ordered depends on `scores`.
    lines: BTreeMap<i64, Rc<str>>,
    /// Names with scores, the biggest on top.
    scores: Vec<(Rc<str>, i64)>,
}
#[derive(Default)]
struct PlayerState {
    board: Board,
    header: Rc<str>,
    footer: Rc<str>,
    tab_name: Option<Rc<str>>,
    prefix: Option<Rc<str>>,
    suffix: Option<Rc<str>>,
    list_changed: bool,
    board_changed: bool,
}
thread_local! {
    static STATES: RefCell<HashMap<Player, PlayerState>> = RefCell::default();
}
fn with<R>(p: Player, f: impl FnOnce(&mut PlayerState) -> R) -> R {
    STATES.with_borrow_mut(|s| f(s.entry(p).or_default()))
}
pub fn forget(p: Player) {
    STATES.with_borrow_mut(|s| s.remove(&p));
}

// Changes are sent once at the end of the tick: scripts set a board line by line.
pub fn board_title(p: Player) -> Option<Rc<str>> {
    with(p, |s| s.board.title.clone())
}
pub fn set_board_title(p: Player, title: Option<Rc<str>>) {
    with(p, |s| {
        s.board_changed |= s.board.title != title;
        s.board.title = title;
    });
}
pub fn board_line(p: Player, n: i64) -> Option<Rc<str>> {
    with(p, |s| s.board.lines.get(&n).cloned())
}
pub fn board_lines(p: Player) -> Vec<Rc<str>> {
    with(p, |s| s.board.lines.values().cloned().collect())
}
pub fn set_board_line(p: Player, n: i64, text: Option<Rc<str>>) {
    if !(1..=15).contains(&n) {
        return;
    }
    with(p, |s| {
        s.board_changed |= s.board.lines.get(&n) != text.as_ref();
        match text {
            Some(t) => drop(s.board.lines.insert(n, t)),
            None => drop(s.board.lines.remove(&n)),
        }
    });
}
pub fn score(p: Player, name: &str) -> Option<i64> {
    with(p, |s| s.board.scores.iter().find(|x| &*x.0 == name).map(|x| x.1))
}
pub fn set_score(p: Player, name: &str, score: Option<i64>) {
    with(p, |s| {
        s.board_changed = true;
        s.board.scores.retain(|x| &*x.0 != name);
        if let Some(n) = score {
            s.board.scores.push((name.into(), n));
            s.board.scores.sort_by_key(|x| std::cmp::Reverse(x.1));
        }
    });
}
pub fn clear_board(p: Player) {
    with(p, |s| {
        s.board = Board::default();
        s.board_changed = true;
    });
}

pub fn tab(p: Player, footer: bool) -> Rc<str> {
    with(p, |s| if footer { s.footer.clone() } else { s.header.clone() })
}
pub fn set_tab(p: Player, footer: bool, text: Rc<str>) {
    with(p, |s| {
        let place = if footer { &mut s.footer } else { &mut s.header };
        s.list_changed |= *place != text;
        *place = text;
    });
}
pub fn tab_name(p: Player) -> Option<Rc<str>> {
    with(p, |s| s.tab_name.clone())
}
pub fn set_tab_name(p: Player, name: Option<Rc<str>>) {
    with(p, |s| s.tab_name = name.clone());
    p.set_tab_name(name.map_or_else(|| p.name(), |n| out(&n)));
}
pub fn affix(p: Player, suffix: bool) -> Option<Rc<str>> {
    with(p, |s| if suffix { s.suffix.clone() } else { s.prefix.clone() })
}
pub fn set_affix(p: Player, suffix: bool, text: Option<Rc<str>>) {
    with(p, |s| if suffix { s.suffix = text } else { s.prefix = text });
}

/// Sends what changed.
pub fn flush() {
    let mut boards = vec![];
    let mut lists = vec![];
    STATES.with_borrow_mut(|all| {
        for (p, s) in all {
            if std::mem::take(&mut s.board_changed) {
                boards.push((*p, s.board.clone()));
            }
            if std::mem::take(&mut s.list_changed) {
                lists.push((*p, s.header.clone(), s.footer.clone()));
            }
        }
    });
    for (p, b) in boards {
        if !p.is_online() {
            continue;
        }
        if b.title.is_none() && b.lines.is_empty() && b.scores.is_empty() {
            p.clear_sidebar();
            continue;
        }
        // lines that were left out are empty
        let last = b.lines.keys().next_back().copied().unwrap_or(0);
        let mut lines: Vec<String> = (1..=last).map(|n| b.lines.get(&n).map(|l| out(l)).unwrap_or_default()).collect();
        lines.extend(b.scores.iter().map(|(n, s)| format!("{} §c{s}", out(n))));
        lines.truncate(15);
        p.sidebar(b.title.as_deref().map(out).unwrap_or_default(), lines);
    }
    for (p, h, f) in lists {
        if p.is_online() {
            p.tab_list(out(&h), out(&f));
        }
    }
}
