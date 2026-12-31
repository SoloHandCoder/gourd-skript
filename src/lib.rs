//! Skript for Gourd: scripts in plain English.
//!
//! A line of a script goes through [`parse`], which finds the row in the [`table`] that fits it, and becomes steps that
//! [`run`] carries out. [`script`] is about whole files; [`files`], [`events`], [`save`] and [`server`] connect everything
//! with Gourd.
mod change;
mod events;
mod files;
mod host;
mod menus;
mod names;
mod parse;
mod pattern;
mod run;
mod save;
mod script;
mod server;
mod state;
mod syntax;
mod table;
mod tags;
mod text;
mod types;
mod value;
mod vars;

#[cfg(test)]
mod guide;
#[cfg(test)]
mod site;
#[cfg(test)]
mod tests;

use gourd_plugin::*;

config! {
    struct Config {
        /// Hours that your time is ahead of UTC, for dates in scripts. For example 1 for Germany in winter, -5 for New York.
        time_zone: f64 = 0.0,
        /// How many players fit on the server, for %max players%. Gourd doesn't tell it to plugins.
        max_players: u32 = 20,
    }
}

#[plugin(name = "Skript")]
fn main(server: &mut Setup) {
    let config = Config::load();
    value::TIME_ZONE.set(if config.time_zone.is_finite() { config.time_zone.clamp(-24.0, 24.0) } else { 0.0 });
    server::MAX_PLAYERS.set(config.max_players);

    server.command("skript [what:reload|enable|disable|list|info|help] [name:text]", files::command).description("Loads and shows scripts").alias("sk").op();
    server.on_join(events::joined);
    server.on_quit(events::quit);
    server.on_chat(events::chat);
    server.on_command(events::command);
    server.on_start(|| {
        crate::names::load(names);
        server::load_names();
        files::start();
    });
    server.every(ticks(1), || {
        server::count_tick();
        files::tick();
        run::guarded(run::next_tick);
        events::tick();
        end_of_tick();
        if run::tick() % 20 == 0 {
            server::watch_idle();
        }
        if run::tick() % 200 == 0 {
            server::end_bans();
        }
    });
    server.on_stop(|| {
        files::stop_all();
        end_of_tick();
    });
}
/// Sends and saves what changed.
fn end_of_tick() {
    state::flush();
    menus::flush();
    save::flush();
}
