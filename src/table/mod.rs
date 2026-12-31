//! All syntax. To add something, add a row to the file where it fits; the guide is made from the rows.
//!
//! A row has patterns (see [`crate::pattern`]), a sentence for the guide, an example that must work, and code that gets the
//! values of the slots by their number: `c.players(0)`, `c.text(1)`, `c.tag("not")`.
mod entities;
mod events;
mod gear;
mod handy;
mod items;
mod language;
mod players;
mod powers;
mod shapes;
mod text;
mod world;

pub use language::order;

use crate::syntax::Table;

pub fn table() -> Table {
    let mut t = Table::default();
    language::sections(&mut t);
    events::rows(&mut t);
    language::rows(&mut t);
    players::rows(&mut t);
    entities::rows(&mut t);
    items::rows(&mut t);
    world::rows(&mut t);
    text::rows(&mut t);
    handy::rows(&mut t);
    gear::rows(&mut t);
    powers::rows(&mut t);
    shapes::rows(&mut t);
    language::last(&mut t);
    t.finish()
}
