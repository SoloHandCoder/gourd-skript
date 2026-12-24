//! Players: chat, titles, side board, tab list, boss bars, food, experience, permissions.
use crate::run::{C, last, set_last};
use crate::server;
use crate::state;
use crate::syntax::{Many, Mode, Table};
use crate::text::{out, uncolored};
use crate::types::*;
use crate::value::{self, Value, player_name};
use gourd_plugin::{Player, broadcast, find_player, players, run_command};
use std::rc::Rc;

fn player(v: &Value) -> Option<Player> {
    match v {
        Value::Player(p) => Some(*p),
        Value::Entity(e) => e.as_player(),
        _ => None,
    }
}
fn text(v: Option<&Value>) -> Option<Rc<str>> {
    v.map(Value::show)
}
fn num(v: Option<&Value>, other: f64) -> f64 {
    v.and_then(Value::num).unwrap_or(other)
}
fn flag(v: Option<&Value>) -> bool {
    matches!(v, Some(Value::Bool(true)))
}
/// Sends text to players and the console.
pub fn send(to: &Value, text: &str) {
    match to {
        Value::Player(p) => p.message(out(text)),
        Value::Console => uncolored(text).lines().for_each(crate::host::info),
        v => {
            if let Some(p) = player(v) {
                p.message(out(text));
            }
        }
    }
}

pub fn rows(t: &mut Table) {
    t.group("Hidden players");
    t.effect(&["hide %players% (from|for) %players%", "hide %players%"], "Others don't see a player any more, also not in the tab list. It ends when one of them leaves. Without `from` it is for everyone, also for those who join later.", "hide player from all players", |c| {
        if c.pattern() == 1 {
            c.players(0).iter().for_each(|p| p.hide());
            return;
        }
        let from = c.players(1);
        for v in c.vals(0) {
            match v {
                Value::Bar(b) => from.iter().for_each(|p| b.hide(*p)),
                Value::Player(p) => from.iter().for_each(|x| p.hide_from(*x)),
                _ => {}
            }
        }
    });
    t.effect(&["(reveal|unhide|show) %players% (to|for|from) %players%", "(reveal|unhide) %players%"], "Shows hidden players again.", "reveal player to all players", |c| {
        if c.pattern() == 1 {
            c.players(0).iter().for_each(|p| p.show());
            return;
        }
        let to = c.players(1);
        for v in c.vals(0) {
            match v {
                Value::Bar(b) => to.iter().for_each(|p| {
                    b.show(*p);
                }),
                Value::Player(p) => to.iter().for_each(|x| p.show_to(*x)),
                _ => {}
            }
        }
    });
    t.expression(&["[(all [[of] the]|the)] hidden players (of|for) %players%", "[(all [[of] the]|the)] players hidden (from|for|by) %players%"], PLAYER, Many::Many, "The players that someone can't see because of a script.", "reveal hidden players of player to player", |c| {
        let who = c.players(0);
        gourd_plugin::players().into_iter().filter(|p| who.iter().any(|w| w != p && !w.can_see(*p))).collect::<Vec<_>>()
    });
    t.condition(&["%players% {can} see %players%", "%players% {is} (visible|invisible:invisible) (to|for) %players%"], "Is a player shown to another, or hidden by a script? What stands between them doesn't matter, see `line of sight` for that.", "if player can see {boss}:\n    send \"There\"", |c| {
        let (viewers, seen) = if c.pattern() == 0 { (0, 1) } else { (1, 0) };
        let (viewers, seen, not) = (c.players(viewers), c.players(seen), c.tag("not") != c.tag("invisible"));
        let ok = !viewers.is_empty() && !seen.is_empty() && viewers.iter().all(|v| seen.iter().all(|s| v.can_see(*s) != not));
        ok != c.tag("not")
    });

    chat(t);
    board(t);
    bars(t);
    about(t);
    rights(t);
}

fn chat(t: &mut Table) {
    t.group("Chat, titles and sounds");
    t.effect(&["(message|send [message[s]]) %objects% [to %players/console%]", "(tell|msg) %players/console% %texts%"], "Sends text to someone. Without `to` it goes to the player of the event or command.", "send \"&aHello %player%!\" to player", |c| {
        let (what, to) = if c.pattern() == 1 { (c.vals(1), c.vals(0)) } else { (c.vals(0), c.vals(1)) };
        for p in &to {
            what.iter().for_each(|w| send(p, &w.show()));
        }
    });
    t.effect(&["(broadcast|announce) %objects% [(to|in) %-worlds%]"], "Sends text to everyone.", "broadcast \"&6%player% found a diamond!\"", |c| {
        let what = c.texts(0);
        let worlds = c.vals(1);
        for w in what {
            if c.has(1) {
                let inside = |p: &Player| worlds.iter().any(|x| matches!(x, Value::World(x) if *x == p.world()));
                players().into_iter().filter(inside).for_each(|p| p.message(out(&w)));
            } else {
                broadcast(out(&w));
            }
        }
    });
    t.effect(&["send [the] action[ ]bar [with text] %object% [to %players%]", "set [the] action[ ]bar of %players% to %object%"], "Shows text above the hotbar.", "send action bar \"&a+5 coins\" to player", |c| {
        let (text, to) = if c.pattern() == 0 { (0, 1) } else { (1, 0) };
        let text = c.say(text)?;
        c.players(to).iter().for_each(|p| p.action_bar(&text));
        Some(())
    });
    t.effect(
        &[
            "(send|show) [a] title %object% [(with|and) subtitle %-object%] [to %players%] [for %-timespan%] [with fade[(-| )]in %-timespan%] [[and] [with] fade[(-| )]out %-timespan%]",
            "(send|show) [a] title %object% [(with|and) subtitle %-object%] for %timespan% to %players%",
            "(send|show) [a] sub[ ]title %object% [to %players%] [for %-timespan%] [with fade[(-| )]in %-timespan%] [[and] [with] fade[(-| )]out %-timespan%]",
        ],
        "Shows big text in the middle of the screen. Gourd always fades in and out in the same time.",
        "send title \"&6Welcome\" with subtitle \"&7Have fun\" to player for 3 seconds",
        |c| {
            let (title, sub, to, time) = match c.pattern() {
                0 => (c.say(0)?, c.say(1), c.players(2), c.ticks(3)),
                1 => (c.say(0)?, c.say(1), c.players(3), c.ticks(2)),
                _ => (String::new(), c.say(0), c.players(1), c.ticks(2)),
            };
            to.iter().for_each(|p| p.title_for(&title, sub.as_deref().unwrap_or(""), gourd_plugin::ticks(time.unwrap_or(70))));
            Some(())
        },
    );
    t.effect(&["(clear|reset|delete) [the] title[s] of %players%", "(clear|reset|delete) %players%'[s] title[s]"], "Takes the title away.", "clear title of player", |c| c.players(0).iter().for_each(|p| p.clear_title()));
    t.effect(&["(clear|reset) [the] chat of %players%", "clear %players%'[s] chat"], "Moves the chat out of sight.", "clear chat of player", |c| c.players(0).iter().for_each(|p| p.message("\n".repeat(100))));
    t.effect(
        &[
            "play sound[s] %texts/sounds% [(in|from) [the] <.+> category] [(at|with) volume %-number%] [(and|at|with)] [pitch %-number%] to %players%",
            "play sound[s] %texts/sounds% [(in|from) [the] <.+> category] [(at|with) volume %-number%] [(and|at|with)] [pitch %-number%] (at|for:for) %locations%",
            "play sound[s] %texts/sounds% [(at|with) volume %-number%] [(and|at|with)] [pitch %-number%] at %location% (for|to) %players%",
            "play sound[s] %texts/sounds% [with] [volume %-number%] [and] [pitch %-number%] [to %players%]",
        ],
        "Plays a sound for players or at a place. Both `ENTITY_PLAYER_LEVELUP` and `entity.player.levelup` work.",
        "play sound \"entity.player.levelup\" with volume 1 and pitch 2 to player",
        |c| {
            let names = c.texts(0);
            let (volume, pitch) = (c.num(1).unwrap_or(1.0) as f32, c.num(2).unwrap_or(1.0) as f32);
            for n in names {
                let Some(n) = crate::names::sound(&n) else {
                    server::unknown("sound", &n);
                    continue;
                };
                let s = gourd_plugin::sound(&*n).volume(volume).pitch(pitch);
                if c.pattern() == 1 && !c.tag("for") {
                    c.locations(3).iter().for_each(|l| l.world.sound(l.pos, s.clone()));
                } else {
                    c.players(if c.pattern() == 2 { 4 } else { 3 }).iter().for_each(|p| p.sound(s.clone()));
                }
            }
        },
    );
    t.effect(&["(make|let|force) %players% [to] (say|send [the] message[s]) %texts%", "force %players% to (say|send [the] message[s]) %texts%"], "Lets a player say something in chat.", "make player say \"I am here\"", |c| {
        for text in c.texts(1) {
            // a slash runs a command, as when they type it
            for p in c.players(0) {
                match text.strip_prefix('/') {
                    Some(cmd) => p.run_command(cmd),
                    None => broadcast(format!("<{}> {}", out(&server::shown_name(p)), out(&text))),
                }
            }
        }
    });
    t.effect(
        &["[execute] [the] [console] command[s] %texts% as [the] console", "[execute] [the] console command[s] %texts%", "(execute|run) [the] command[s] %texts% [by %-players/console%]", "(make|let) %players/console% [to] (execute|run) [the] command[s] %texts%", "[execute] [the] %players/console% [to] (execute|run) [the] command[s] %texts%", "[execute] [the] %players/console% command[s] %texts%", "(execute|run) [the] command[s] %texts% as %players/console%", "(make|let|force) [the] %players/console% [to] (execute|run) [the] [command[s]] %texts%"],
        "Runs a command, as the console or as a player.",
        "execute console command \"/give %player% diamond\"",
        |c| {
            let (texts, who) = match c.pattern() {
                0 | 1 => (0, None),
                2 | 6 => (0, Some(1)),
                _ => (1, Some(0)),
            };
            let who = who.map(|w| c.vals(w)).filter(|w| !w.is_empty()).unwrap_or_else(|| [Value::Console].into_iter().collect());
            for cmd in c.texts(texts) {
                let cmd = uncolored(cmd.trim_start_matches('/'));
                for w in &who {
                    match player(w) {
                        Some(p) => p.run_command(&cmd),
                        None => run_command(&cmd),
                    }
                }
            }
        },
    );
    t.effect(&["log %texts% [(to|in) [file[s]] %-texts%]"], "Writes to the server's log, or to a file in plugins/skript/logs.", "log \"%player% opened the vault\" to file \"vault\"", |c| {
        let files = c.texts(1);
        for l in c.texts(0) {
            if files.is_empty() {
                crate::host::info(&uncolored(&l));
            }
            files.iter().for_each(|f| server::log_to(f, &uncolored(&l)));
        }
    });
    t.effect(&["open book %item% (to|for) %players%", "show book %item% to %players%"], "Shows a written book. Not possible in Gourd yet, so the lore of the item is sent as text.", "open book player's tool to player", |c| {
        let i = c.item(0)?;
        let lines: Vec<String> = i.item.lore_lines().iter().map(|l| crate::text::from_game(l)).collect();
        c.players(1).iter().for_each(|p| p.message(out(&lines.join("\n"))));
        Some(())
    });

    t.effect(&["stop [playing] (all:all sound[s]|sound[s] %-texts%) [[in] [the] %-text% category] [(from playing to|for) %players%]"], "Ends sounds.", "stop sound \"block.chest.open\" for player", |c| {
        let what: Vec<String> = if c.tag("all") {
            vec!["*".into()]
        } else {
            c.texts(0).iter().filter_map(|s| crate::names::sound(s)).map(|s| s.to_string()).collect()
        };
        let place = c.text(1).filter(|t| t.chars().all(|c| c.is_ascii_alphabetic())).map_or("*".into(), |t| t.to_lowercase());
        for p in c.players(2) {
            what.iter().for_each(|w| run_command(if w == "*" && place == "*" { format!("stopsound {}", p.name()) } else { format!("stopsound {} {place} {w}", p.name()).trim_end_matches(" *").to_owned() }));
        }
    });
    t.group("Clickable text");
    t.note(&["<link:https://example.com>text", "<cmd:/spawn>text", "<sgt:/msg >text", "<copy:text>text", "<tooltip:text>text"], "Opens a page, runs a command, writes something into the chat bar, copies, or shows text under the mouse. It lasts until the next such tag or `</link>`, `</cmd>` and so on.", "send \"<cmd:/spawn><tooltip:&7Click me>&a[Go to spawn]\"");
}

fn board(t: &mut Table) {
    t.group("Side board and tab list");
    t.property("(score[ ]board|side[ ]bar) title", "players", TEXT, "The title of the board at the right side. Every player has an own board.", "set title of player's scoreboard to \"&6&lMy Server\"", |v, _| state::board_title(player(v)?))
        .settable(TEXT, |v, new, _| {
            if let Some(p) = player(v) {
                state::set_board_title(p, text(new));
            }
        });
    t.expression(&["[the] (title|name) of %players%'[s] (score[ ]board|side[ ]bar)", "[the] (title|name) of [the] (score[ ]board|side[ ]bar) (of|for) %players%"], TEXT, Many::As(0), "Other words for the title.", "set title of sidebar of player to \"&6Stats\"", |c| c.players(0).into_iter().filter_map(state::board_title).collect::<Vec<_>>())
        .settable(TEXT, |v, new, _| {
            if let Some(p) = player(v) {
                state::set_board_title(p, text(new));
            }
        });
    t.expression(
        &["[the] line %number% (of|on|in) %players%'[s] (score[ ]board|side[ ]bar)", "[the] line %number% (of|on|in) [the] (score[ ]board|side[ ]bar) (of|for) %players%", "[the] (score[ ]board|side[ ]bar) line %number% (of|for) %players%"],
        TEXT,
        Many::As(1),
        "A line of the board, 1 at the top to 15.",
        "set line 1 of player's scoreboard to \"&fMoney: &a%{money::%player%}%\"",
        |c| {
            let n = c.num(0).unwrap_or(0.0) as i64;
            c.players(1).into_iter().filter_map(|p| state::board_line(p, n)).collect::<Vec<_>>()
        },
    )
    .changed(TEXT | NUM | BOOL, |c, mode, new| {
        let n = c.num(0).unwrap_or(0.0) as i64;
        let new = if matches!(mode, Mode::Set | Mode::Add) { text(new.first()) } else { None };
        c.players(1).into_iter().for_each(|p| state::set_board_line(p, n, new.clone()));
    });
    t.expression(&["[(all [[of] the]|the)] lines of %players%'[s] (score[ ]board|side[ ]bar)", "[(all [[of] the]|the)] lines of [the] (score[ ]board|side[ ]bar) (of|for) %players%", "[the] (score[ ]board|side[ ]bar) lines of %players%"], TEXT, Many::Many, "All lines of the board at once.", "set lines of player's scoreboard to \"&7Hello\", \"\" and \"&aplay.example.com\"", |c| {
        c.players(0).into_iter().flat_map(state::board_lines).collect::<Vec<_>>()
    })
    .changed(TEXT | NUM, |c, mode, new| {
        for p in c.players(0) {
            let old = if mode == Mode::Add { state::board_lines(p).len() } else { 0 };
            if mode != Mode::Add {
                (1..=15).for_each(|n| state::set_board_line(p, n, None));
            }
            if matches!(mode, Mode::Set | Mode::Add) {
                new.iter().enumerate().for_each(|(i, v)| state::set_board_line(p, (old + i + 1) as i64, Some(v.show())));
            }
        }
    });
    t.expression(&["[the] score [of] %text% (in|on|of) [the] (score[ ]board|side[ ]bar) (of|for) %players%", "[the] score [of] %text% (in|on|of) %players%'[s] (score[ ]board|side[ ]bar)"], NUM, Many::As(1), "A line with a number; the biggest is on top.", "set score \"&aKills\" in sidebar of player to {kills::%player%}", |c| {
        let name = c.text(0).unwrap_or_else(|| "".into());
        c.players(1).into_iter().filter_map(|p| state::score(p, &name).map(|n| n as f64)).collect::<Vec<_>>()
    })
    .changed(NUM, |c, mode, new| {
        let name = c.text(0).unwrap_or_else(|| "".into());
        let n = new.first().and_then(Value::num).unwrap_or(0.0) as i64;
        for p in c.players(1) {
            let old = state::score(p, &name).unwrap_or(0);
            state::set_score(p, &name, match mode {
                Mode::Set => Some(n),
                Mode::Add => Some(old + n),
                Mode::Remove | Mode::RemoveAll => Some(old - n),
                _ => None,
            });
        }
    });
    t.effect(&["(clear|wipe|delete|remove|reset|hide) [the] (score[ ]board|side[ ]bar) (of|for|from) %players%", "(clear|wipe|delete|remove|reset|hide) %players%'[s] (score[ ]board|side[ ]bar)"], "Takes the board away.", "clear scoreboard of player", |c| c.players(0).into_iter().for_each(state::clear_board));
    t.property("(player|tab)[ ]list (footer:footer|header) [text|message]", "players", TEXT, "Text above or below the list of players (Tab key). Several texts become several lines.", "set player list header of player to \"&6My Server\"", |v, c| Some(state::tab(player(v)?, c.tag("footer"))))
        .changed(TEXT | NUM, |c, mode, new| {
            let text = if mode == Mode::Set { new.iter().map(|v| v.show().to_string()).collect::<Vec<_>>().join("\n") } else { String::new() };
            c.players(0).into_iter().for_each(|p| state::set_tab(p, c.tag("footer"), text.as_str().into()));
        });
    t.expression(&["[the] (footer:footer|header) of %players%'[s] (tab|player)[ ]list", "%players%'[s] (tab|player)[ ]list'[s] (footer:footer|header)"], TEXT, Many::As(0), "The same in other words.", "set the header of player's tab list to \"&bHi\"", |c| {
        let foot = c.tag("footer");
        c.players(0).into_iter().map(|p| state::tab(p, foot)).collect::<Vec<_>>()
    })
    .settable(TEXT, |v, new, c| {
        if let Some(p) = player(v) {
            state::set_tab(p, c.tag("footer"), text(new).unwrap_or_else(|| "".into()));
        }
    });
    t.effect(&["set [the] tab[ ]list header to %texts% and footer to %texts% for %players%", "set [the] (tab[ ]list|tab) header and footer (of|for) %players% to %texts% and %texts%"], "Header and footer at once.", "set tab list header to \"&6Hello\" and footer to \"&7Bye\" for all players", |c| {
        let (h, f, p) = if c.pattern() == 0 { (0, 1, 2) } else { (1, 2, 0) };
        let (h, f) = (c.texts(h).join("\n"), c.texts(f).join("\n"));
        for p in c.players(p) {
            state::set_tab(p, false, h.as_str().into());
            state::set_tab(p, true, f.as_str().into());
        }
    });
    t.property("(player|tab)[ ]list name[s]", "players", TEXT, "The name in the list of players.", "set tab list name of player to \"&c[Admin] &f%player%\"", |v, _| {
        let p = player(v)?;
        Some(state::tab_name(p).unwrap_or_else(|| player_name(p)))
    })
    .settable(TEXT, |v, new, _| {
            if let Some(p) = player(v) {
                state::set_tab_name(p, text(new));
            }
        });
}

fn bars(t: &mut Table) {
    t.group("Boss bars");
    t.effect(
        &["(create|make) [a] [new] [%-color%] boss[ ]bar [(with title|titled|named|with name)] [%-text%] [for %-players%]", "(show|send) [a] [%-color%] boss[ ]bar [(with title|titled|named)] %text% to %players%"],
        "Makes a bar at the top of the screen. The new one is `last created boss bar`; keep it in a variable.",
        "create red boss bar titled \"&cDragon\" for all players\nset {-bar} to last created boss bar",
        |c| {
            let title = c.say(1).unwrap_or_default();
            let bar = gourd_plugin::boss_bar(title.as_str()).color(bar_color(c.one(0).as_ref())).progress(1.0);
            c.players(2).into_iter().for_each(|p| {
            bar.show(p);
        });
            server::own_bar(bar);
            set_last("bar", Value::Bar(bar));
            server::BARS.with_borrow_mut(|b| b.insert(format!("{bar:?}"), (title.into(), 100.0)));
        },
    )
    .with_body("bar");
    t.expression(&["[the] [last[ly]] (created|made) boss[ ]bar"], BAR, Many::One, "The newest boss bar.", "set {-bar} to last created boss bar", |_| last("bar"));
    t.effect(&["(add|show) [boss[ ]bar] %bossbars% to %players%", "(add|show) %players% to [the] [boss[ ]bar] %bossbars%"], "Shows a bar to players.", "show {-bar} to player", |c| {
        let (b, p) = if c.pattern() == 0 { (0, 1) } else { (1, 0) };
        let ps = c.players(p);
        each_bar(c, b, |b| ps.iter().for_each(|p| {
            b.show(*p);
        }));
    });
    // a variable can have a bar or a player
    fn hide(c: &mut C) {
        let from = c.players(1);
        for v in c.vals(0) {
            match v {
                Value::Bar(b) => from.iter().for_each(|p| b.hide(*p)),
                Value::Player(p) => from.iter().for_each(|x| p.hide_from(*x)),
                _ => {}
            }
        }
    }
    t.effect(&["(remove|hide) [boss[ ]bar] %bossbars% from %players%"], "Hides a bar.", "hide {-bar} from player", hide);
    t.effect(&["(delete|remove|destroy) [the] boss[ ]bar %bossbars%"], "Removes a bar for good.", "delete boss bar {-bar}", |c| each_bar(c, 0, |b| b.remove()));
    t.property("((boss[ ]bar|bar) (title|name)|title)", "bossbars", TEXT, "The text of a bar.", "set title of {-bar} to \"&aNew text\"", |v, _| bar_info(v, |i| i.0.clone())).settable(TEXT, |v, new, _| {
        if let (Value::Bar(b), Some(t)) = (v, text(new)) {
            b.set_title(out(&t));
            server::BARS.with_borrow_mut(|x| x.entry(format!("{b:?}")).or_default().0 = t);
        }
    });
    t.property("[(boss[ ]bar|bar)] (progress|percentage)", "bossbars", NUM, "How full a bar is, from 0 to 100.", "set progress of {-bar} to 50", |v, _| bar_info(v, |i| i.1)).settable(NUM, |v, new, _| {
        if let Value::Bar(b) = v {
            let n = num(new, 100.0).clamp(0.0, 100.0);
            b.set_progress((n / 100.0) as f32);
            server::BARS.with_borrow_mut(|x| x.entry(format!("{b:?}")).or_default().1 = n);
        }
    });
    t.effect(&["set [the] (boss[ ]bar|bar) colo[u]r of %bossbars% to %color%", "set %bossbars%'[s] (boss[ ]bar|bar) colo[u]r to %color%"], "The colour of a bar: pink, blue, red, green, yellow, purple or white.", "set boss bar color of {-bar} to green", |c| {
        let color = bar_color(c.one(1).as_ref());
        each_bar(c, 0, |b| b.set_color(color));
    });
}
fn bar_info<R>(v: &Value, f: impl FnOnce(&(Rc<str>, f64)) -> R) -> Option<R> {
    let Value::Bar(b) = v else { return None };
    server::BARS.with_borrow(|x| x.get(&format!("{b:?}")).map(f))
}
fn each_bar(c: &mut C, slot: usize, f: impl Fn(gourd_plugin::BossBar)) {
    for v in c.vals(slot) {
        if let Value::Bar(b) = v {
            f(b);
        }
    }
}
fn bar_color(v: Option<&Value>) -> &'static str {
    let Some(Value::Color(c)) = v else { return "purple" };
    match crate::text::color_name(*c).as_str() {
        "red" | "dark red" => "red",
        "blue" | "aqua" | "dark aqua" | "dark blue" => "blue",
        "green" | "dark green" => "green",
        "yellow" | "gold" => "yellow",
        "light purple" => "pink",
        "white" | "gray" => "white",
        _ => "purple",
    }
}

fn about(t: &mut Table) {
    t.group("Players");
    t.expression(&["[(all [[of] the]|the)] [online] players", "every[one| player]"], PLAYER, Many::Many, "Everyone online.", "send \"Hi\" to all players", |_| players());
    t.expression(&["[(all [[of] the]|the)] [online] players in [world[s]] %worlds%"], PLAYER, Many::Many, "Everyone in a world.", "loop all players in world \"world_nether\":\n    send \"Hot here\" to loop-player", |c| {
        c.vals(0).iter().filter_map(|w| if let Value::World(w) = w { Some(w.players()) } else { None }).flatten().collect::<Vec<_>>()
    });
    t.expression(&["[(all [[of] the]|the)] op[erator][s]"], PLAYER, Many::Many, "All operators who are online.", "send \"Help needed\" to all ops", |_| players().into_iter().filter(|p| p.is_op()).collect::<Vec<_>>());
    t.expression(&["[the] [online] player (count|amount|number)", "[the] (amount|number|size|count) of [all] [the] [online] players"], NUM, Many::One, "How many are online.", "send \"%player count% online\"", |_| players().len());
    t.expression(&["[(all [[of] the]|the)] offline[ ]players"], PLAYER, Many::Many, "Everyone who was here before, also those online.", "send \"%size of offline players% players have been here\"", |_| value::known_players());
    t.expression(&["[the] max[imum] [number of] player[s] [(count|amount|number)]"], NUM, Many::One, "How many can be online, as the option max_players in plugins/skript/config.toml says.", "send \"%player count%/%max players%\"", |_| server::max_players() as usize);
    t.expression(&["[the] offline[ ]player %text%", "[the] player %text%"], PLAYER, Many::One, "Someone by name. Offline players must have been here before.", "send \"%offline player \"Notch\"%\"", |c| {
        let n = c.text(0)?;
        find_player(&n).or_else(|| (c.pattern() == 0).then(|| value::known_player(&n)).flatten())
    });
    t.expression(&["player[s] from %texts%"], PLAYER, Many::As(0), "A player from a unique id.", "set {_p} to player from {_uuid}", |c| c.texts(0).iter().filter_map(|t| value::player_from_uuid(t)).collect::<Vec<_>>());
    t.check(&["%players% {is} (online|off:offline|connected)"], "Is someone on the server?", "if {_friend} is online:\n    send \"Hi\" to {_friend}", |v, c| player(v).is_some_and(|p| p.is_online()) != c.tag("off"));
    t.check(&["%players% {has} [already] played [on (this|the) server] (before|already)"], "Were they here before?", "if player has played before:\n    send \"Welcome back\"", |v, _| player(v).is_some_and(server::played_before));
    t.check(&["%players% {is} [a[n]] op[erator][s]", "%players% {is} [a] server op[erator][s]"], "Are they an operator?", "if player is op:\n    send \"Boss\"", |v, _| player(v).is_some_and(|p| p.is_op()));
    t.check(&["%players% {is} (sneaking|crouching)"], "Do they sneak?", "if player is sneaking:\n    cancel event", |v, _| player(v).is_some_and(|p| p.is_sneaking()));
    t.check(&["%players% {is} sprinting"], "Do they run?", "if player is sprinting:\n    send \"Fast\"", |v, _| player(v).is_some_and(|p| p.is_sprinting()));
    t.check(&["%players% {is} flying"], "Do they fly?", "if player is flying:\n    make player stop flying", |v, _| player(v).is_some_and(|p| p.is_flying()));
    t.check(&["%players% {can} fly"], "Are they allowed to fly?", "if player can fly:\n    send \"Up you go\"", |v, _| player(v).is_some_and(|p| p.can_fly()));
    t.property("(display|nick|chat|custom)[ ]name[s]", "players/entities", TEXT, "The name in chat and in the tab list, or over a mob.", "set display name of player to \"&cBoss\"", |v, _| match player(v) {
        Some(p) => Some(server::shown_name(p).into()),
        None => v.entity().map(|e| crate::text::from_game(&e.display_name())),
    })
    .settable(TEXT, |v, new, _| {
        let name = text(new);
        match (player(v), v.entity()) {
            (Some(p), _) => server::set_shown_name(p, name),
            (None, Some(e)) => e.set_name(name.map(|n| out(&n)).unwrap_or_default()),
            _ => {}
        }
    });
    t.property("[chat] (suffix:suffix|prefix)", "players", TEXT, "Text before or after the name in chat.", "set prefix of player to \"&7[VIP] \"", |v, c| state::affix(player(v)?, c.tag("suffix"))).settable(TEXT, |v, new, c| {
            if let Some(p) = player(v) {
                state::set_affix(p, c.tag("suffix"), text(new));
            }
        });
    t.property("uuid[s]", "players/entities", TEXT, "The unique id.", "send uuid of player", |v, _| v.entity().map(value::entity_uuid));
    t.property("ping", "players", NUM, "How slow the connection is, in milliseconds.", "send \"Your ping: %player's ping%\"", |v, _| player(v).map(|p| p.ping()));
    t.property("IP[s][( |-)address[es]]", "players", TEXT, "The address they come from.", "log \"%player%: %IP of player%\"", |v, _| {
        // without the port
        player(v).map(|p| p.address()).map(|a| a.rsplit_once(':').filter(|x| x.1.parse::<u16>().is_ok() && (!x.0.contains(':') || x.0.ends_with(']'))).map_or(a.clone(), |x| x.0.to_owned()))
    });
    t.property("[([currently] selected|current)] [game] (language|locale) [setting]", "players", TEXT, "The language of their game.", "if player's language is \"de_de\":\n    send \"Hallo\"", |v, _| player(v).map(|p| p.language()));
    t.property("client brand", "players", TEXT, "What their game calls itself, such as vanilla or fabric.", "send client brand of player", |v, _| player(v).map(|p| p.brand()));
    t.property("game[ ]mode", "players", MODE, "Survival, creative, adventure or spectator.", "set player's gamemode to creative", |v, _| player(v).map(|p| Value::Mode(p.gamemode()))).settable(MODE, |v, new, _| {
        if let Some(p) = player(v) {
            p.set_gamemode(if let Some(Value::Mode(m)) = new { *m } else { gourd_plugin::GameMode::Survival });
        }
    });
    t.expression(&["[the] (food|hunger)[[ ](level|met(er|re)|bar)] [of %players%]", "%players%'[s] (food|hunger)[[ ](level|met(er|re)|bar)]"], NUM, Many::As(0), "How full they are, from 0 to 10 in steps of a half, like the hearts.", "set player's food level to 10", |c| {
        c.players(0).iter().map(|p| p.food() as f64 / 2.0).collect::<Vec<_>>()
    })
    .settable(NUM, |v, new, _| {
            if let Some(p) = player(v) {
                p.set_food((num(new, 10.0) * 2.0).round().clamp(0.0, 20.0) as i32);
            }
        });
    t.property("saturation", "players", NUM, "How long the food lasts.", "set saturation of player to 5", |v, _| player(v).map(|p| p.saturation())).settable(NUM, |v, new, _| {
            if let Some(p) = player(v) {
                p.set_saturation(num(new, 5.0).clamp(0.0, 20.0) as f32);
            }
        });
    t.effect(&["feed [the] %players% [by %-number% [beef[s]] [bar[s]]]"], "Fills the food bar.", "feed player", |c| {
        let by = c.num(1);
        c.players(0).iter().for_each(|p| p.set_food(by.map_or(20, |b| (p.food() + (b * 2.0) as i32).clamp(0, 20))));
    });
    t.property("([xp|exp[erience]] level|level)[s]", "players", NUM, "The level of experience.", "add 1 to level of player", |v, _| player(v).map(|p| p.level())).settable(NUM, |v, new, _| {
            if let Some(p) = player(v) {
                p.set_level(num(new, 0.0).max(0.0) as i32);
            }
        });
    t.property("level progress", "players", NUM, "How full the experience bar is, from 0 to 1.", "set level progress of player to 0.5", |v, _| player(v).map(|p| p.xp_progress())).settable(NUM, |v, new, _| {
            if let Some(p) = player(v) {
                p.set_xp_progress(num(new, 0.0).clamp(0.0, 1.0) as f32);
            }
        });
    t.property("[total] (experience|exp|xp) [points]", "players", NUM, "All experience points together.", "add 100 to player's experience", |v, _| player(v).map(server::experience)).settable(NUM, |v, new, _| {
        if let Some(p) = player(v) {
            server::set_experience(p, num(new, 0.0));
        }
    });
    t.property("fl(y[ing]|ight) (mode|state)", "players", BOOL, "Can they fly?", "set flight mode of player to true", |v, _| player(v).map(|p| p.can_fly())).settable(BOOL, |v, new, _| {
            if let Some(p) = player(v) {
                p.allow_flight(flag(new));
            }
        });
    t.effect(&["(allow|enable) (fly|flight) (for|to) %players%", "off:(disallow|disable) (fly|flight) (for|to) %players%", "allow %players% to fly"], "Allows or forbids flying.", "enable flight for player", |c| {
        let on = !c.tag("off");
        c.players(0).iter().for_each(|p| p.allow_flight(on));
    });
    t.effect(&["(force|make) %players% [to] stop:stop fl(y|ying)", "(force|make) %players% [to] [start] fl(y|ying)"], "Lets players fly or land.", "make player fly", |c| {
        let on = !c.tag("stop");
        for p in c.players(0) {
            if on {
                p.allow_flight(true);
            }
            p.set_flying(on);
        }
    });
    t.property("(walk[ing]|fly:fl(y[ing]|ight))[( |-)]speed", "players", NUM, "How fast they are. 0.2 is normal for walking, 0.1 for flying; 1 is the most.", "set walk speed of player to 0.4", |v, c| player(v).map(|p| if c.tag("fly") { p.fly_speed() as f64 * 0.1 } else { p.walk_speed() as f64 * 0.2 }).map(|n| (n * 1000.0).round() / 1000.0)).settable(NUM, |v, new, c| {
        if let Some(p) = player(v) {
            let n = |normal: f64| (num(new, normal).clamp(-1.0, 1.0) / normal) as f32;
            if c.tag("fly") { p.set_fly_speed(n(0.1)) } else { p.set_walk_speed(n(0.2)) }
        }
    });
    t.property("[([currently] selected|current)] hotbar slot[s]", "players", NUM, "The selected slot, from 0 to 8.", "set hotbar slot of player to 0", |v, _| player(v).map(|p| p.hotbar_slot())).settable(NUM, |v, new, _| {
            if let Some(p) = player(v) {
                p.set_hotbar_slot(num(new, 0.0).clamp(0.0, 8.0) as u8);
            }
        });
    t.effect(&["force %players% to respawn", "respawn %players%"], "Presses the respawn button for them.", "force player to respawn", |c| c.players(0).iter().for_each(|p| p.respawn()));
    t.expression(&["[the] last login of %players%", "%players%'[s] last login"], DATE, Many::As(0), "When they joined the last time.", "send \"Last seen %last login of {_p}%\"", |c| c.players(0).into_iter().filter_map(|p| server::login(p, false)).collect::<Vec<_>>());
    t.expression(&["[the] first login of %players%", "%players%'[s] first login"], DATE, Many::As(0), "When they joined for the first time.", "send \"Here since %first login of player%\"", |c| c.players(0).into_iter().filter_map(|p| server::login(p, true)).collect::<Vec<_>>());
    t.expression(&["[the] last attacker of %entity%", "%entity%'[s] last attacker"], ENTITY, Many::One, "Who hit someone last.", "send \"%last attacker of player%\"", |c| c.entity(0).and_then(server::last_attacker));
    t.property("(money|balance|[bank] account)", "players", NUM, "Gourd has no money of its own; this is the variable {money::%player%}.", "add 50 to player's balance", |v, _| player(v).map(server::money)).settable(NUM, |v, new, _| {
            if let Some(p) = player(v) {
                server::set_money(p, num(new, 0.0));
            }
        });
}

fn rights(t: &mut Table) {
    t.group("Permissions, kick and ban");
    t.condition(&["%players/console% {has} [the] permission[s] %texts%"], "Do they have a permission?", "if player has permission \"skript.vip\":\n    send \"VIP\"", |c| {
        let (who, what) = (c.vals(0), c.texts(1));
        let any = c.is_or(1);
        !who.is_empty()
            && who.iter().all(|w| {
                let has = |t: &Rc<str>| player(w).is_none_or(|p| server::may(p, t));
                if any { what.iter().any(has) } else { what.iter().all(has) }
            })
    });
    t.effect(&["(grant|give) [the] permission[s] %texts% to %players%", "(grant|give) %players% [the] permission[s] %texts%"], "Gives a permission for good; it is written to plugins/permissions.toml.", "give permission \"skript.vip\" to player", |c| {
        let (a, b) = if c.pattern() == 0 { (0, 1) } else { (1, 0) };
        let what = c.texts(a);
        c.players(b).iter().for_each(|p| what.iter().for_each(|w| p.grant(w)));
    });
    t.effect(&["(revoke|take|remove) [the] permission[s] %texts% from %players%"], "Takes a permission away.", "revoke permission \"skript.vip\" from player", |c| {
        let what = c.texts(0);
        c.players(1).iter().for_each(|p| what.iter().for_each(|w| p.revoke(w)));
    });
    t.effect(&["[de:de[-]]op %players%"], "Makes someone an operator, or takes it away.", "op {_player}", |c| {
        let word = if c.tag("de") { "deop" } else { "op" };
        c.players(0).into_iter().for_each(|p| run_command(format!("{word} {}", player_name(p))));
    });
    t.effect(&["kick %players% [(by reason of|because [of]|on account of|due to|for|with reason) %-text%]"], "Throws someone out.", "kick player due to \"&cNo spam\"", |c| {
        let why = c.say(1).unwrap_or_else(|| "Kicked from the server".into());
        c.players(0).iter().for_each(|p| p.kick(&why));
    });
    t.effect(
        &["ban %texts/players% [(by reason of|because [of]|on account of|due to|with reason) %-text%] [for %-timespan%]", "ban kick:and kick %texts/players% [(by reason of|because [of]|on account of|due to) %-text%] [for %-timespan%]"],
        "Bans someone by name. With a time the ban ends by itself.",
        "ban player due to \"griefing\" for 3 days",
        |c| {
            let why = c.text(1).map(|t| uncolored(&t).replace('\n', " ")).unwrap_or_default();
            let time = c.span(2);
            for name in c.texts(0).into_iter().filter(|n| server::is_player_name(n)) {
                run_command(format!("ban {name} {why}"));
                server::ban_until(&name, Some(time.unwrap_or(i64::MAX)));
            }
        },
    );
    t.check(&["%texts/players% {is} banned"], "Did a script ban them? Bans and pardons typed as commands aren't seen.", "if player is banned:\n    send \"How did you get in?\"", |v, _| server::is_banned(&player(v).map_or_else(|| v.show(), player_name)));
    t.effect(&["(unban|pardon) %texts/players%"], "Ends a ban.", "unban \"Notch\"", |c| {
        for name in c.texts(0).into_iter().filter(|n| server::is_player_name(n)) {
            run_command(format!("pardon {name}"));
            server::ban_until(&name, None);
        }
    });
    t.effect(&["(IP(-| |)ban|ban IP[s] of) %players% [(by reason of|because [of]|on account of|due to|with reason) %-text%]"], "Bans the address of someone.", "ip-ban player", |c| c.players(0).into_iter().for_each(|p| run_command(format!("ban-ip {}", player_name(p)))));
    t.effect(&["add %players% to [the] white[ ]list", "remove:remove %players% from [the] white[ ]list"], "Changes who may join while the whitelist is on.", "add {_player} to whitelist", |c| {
        let word = if c.tag("remove") { "remove" } else { "add" };
        c.players(0).into_iter().for_each(|p| run_command(format!("whitelist {word} {}", player_name(p))));
    });
    t.effect(&["(enable|turn on) [the] white[ ]list", "off:(disable|turn off) [the] white[ ]list"], "Switches the whitelist.", "enable whitelist", |c| run_command(if c.tag("off") { "whitelist off" } else { "whitelist on" }));
}
