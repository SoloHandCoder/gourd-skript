//! Chest menus. Items in them can't be taken out: clicks run events instead.
use crate::run::set_last;
use crate::text::out;
use crate::value::{Inv, MenuData, Value};
use gourd_plugin::{Click, Item, Player};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

thread_local! {
    static OPEN: RefCell<HashMap<Player, Rc<MenuData>>> = RefCell::default();
    static IDS: Cell<u32> = const { Cell::new(0) };
    /// Slots that changed and must be sent.
    static CHANGED: RefCell<Vec<Rc<MenuData>>> = const { RefCell::new(vec![]) };
}

pub fn new(title: Rc<str>, rows: usize) -> Rc<MenuData> {
    IDS.set(IDS.get() + 1);
    let m = MenuData { id: IDS.get(), title: RefCell::new(title), items: RefCell::new(vec![Item::empty(); rows.clamp(1, 6) * 9]), viewers: RefCell::default() };
    let m = Rc::new(m);
    set_last("menu", Value::Inv(Inv::Menu(m.clone())));
    m
}
pub fn open(m: &Rc<MenuData>, p: Player) {
    let items = m.items.borrow().clone();
    let mut menu = gourd_plugin::menu(out(&m.title.borrow()), (items.len() / 9) as u8);
    for (slot, i) in items.into_iter().enumerate() {
        let m = m.clone();
        menu = menu.button(slot, i, move |c: &mut Click| crate::server::menu_click(&m, c));
    }
    let closing = m.clone();
    menu = menu.on_close(move |p| {
        closing.viewers.borrow_mut().retain(|v| *v != p);
        let was_open = OPEN.with_borrow_mut(|o| {
            let this = o.get(&p).is_some_and(|x| Rc::ptr_eq(x, &closing));
            if this {
                o.remove(&p);
            }
            this
        });
        if was_open {
            crate::server::menu_closed(&closing, p);
        }
    });
    menu.open(p);
    // the old one was closed just now
    OPEN.with_borrow_mut(|o| o.insert(p, m.clone()));
    m.viewers.borrow_mut().push(p);
    crate::events::menu_moved(p, Inv::Menu(m.clone()), true);
}
/// What a player looks at.
pub fn current(p: Player) -> Option<Rc<MenuData>> {
    OPEN.with_borrow(|o| o.get(&p).cloned())
}
/// A slot changed; everyone who looks at it gets it at the end of the tick.
pub fn update(m: &Rc<MenuData>, _slot: usize) {
    if m.viewers.borrow().is_empty() {
        return;
    }
    CHANGED.with_borrow_mut(|c| {
        if !c.iter().any(|x| Rc::ptr_eq(x, m)) {
            c.push(m.clone());
        }
    });
}
pub fn flush() {
    for m in CHANGED.take() {
        let viewers: Vec<Player> = m.viewers.borrow().clone();
        for p in viewers {
            let items = m.items.borrow().clone();
            let click = Click { player: p, slot: 0, left: true, right: false };
            for (slot, i) in items.into_iter().enumerate() {
                click.set_item(slot, i);
            }
        }
    }
}
