//! Loads the files with scripts, and has the command `/skript`.
use crate::events::{self, fire_in};
use crate::host;
use crate::parse::Problem;
use crate::run::guarded;
use crate::save;
use crate::script::{self, Arg, Command, Loading, Script};
use crate::syntax::Source;
use crate::types;
use gourd_plugin::{CommandHandle, Ctx, Player, Result, file_exists, list_files, new_command, read_file, write_file};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

/// How long loading may take in one tick, in milliseconds.
const SLICE: u64 = 250;

enum Work {
    Variables(save::Loader),
    /// Read these files and their first lines.
    Read(VecDeque<String>, Vec<Loading>, Answer),
    /// Understand them, one part after the other.
    Understand(VecDeque<Loading>, Vec<Rc<Script>>, Answer),
}
/// Who wants to know how it went.
#[derive(Clone, Default)]
struct Answer {
    player: Option<Player>,
    /// The server just started.
    start: bool,
    all: bool,
    since: u64,
}
#[derive(Default)]
struct Files {
    work: Option<Work>,
    waiting: VecDeque<(Vec<String>, Answer)>,
    commands: HashMap<String, Vec<CommandHandle>>,
    /// Some script uses `last attacker` or makes things invulnerable.
    damage: bool,
}
thread_local!(static FILES: RefCell<Files> = RefCell::default());

/// A file that is a script; the ones that begin with `-` are off.
pub fn is_script(path: &str) -> bool {
    let inside = ["variables/", "logs/", "lang/", "backups/"];
    path.to_lowercase().ends_with(".sk") && !inside.iter().any(|i| path.starts_with(i))
}
pub fn is_off(path: &str) -> bool {
    path.split('/').any(|p| p.starts_with('-'))
}
fn all_scripts() -> Vec<String> {
    list_files("").into_iter().map(|f| f.path).filter(|p| is_script(p)).collect()
}
/// Finds a file by the name someone typed: without folder, `.sk` or `-`.
pub fn find_file(files: &[String], name: &str) -> std::result::Result<String, String> {
    let bare = |p: &str| {
        let p = p.to_lowercase().replace('\\', "/");
        let p = p.strip_suffix(".sk").unwrap_or(&p).to_owned();
        p.split('/').map(|p| p.trim_start_matches('-')).collect::<Vec<_>>().join("/")
    };
    let want = bare(name.trim().trim_matches('/'));
    if want.is_empty() {
        return Err("which file? For example: /skript reload welcome".into());
    }
    let fits: Vec<&String> = files.iter().filter(|f| bare(f) == want || bare(f).ends_with(&format!("/{want}"))).collect();
    match fits[..] {
        [one] => Ok(one.clone()),
        [] => {
            let near = files.iter().map(|f| (crate::names::distance(&bare(f), &want), f)).min().filter(|d| d.0 <= 3);
            Err(format!("there is no script \"{name}\"{}", near.map_or(String::new(), |n| format!("; did you mean \"{}\"?", n.1))))
        }
        // the shortest if it is exactly that
        _ => fits.iter().find(|f| bare(f) == want).map(|f| f.to_string()).ok_or_else(|| {
            let all: Vec<&str> = fits.iter().map(|f| f.as_str()).collect();
            format!("there are several: {}", all.join(", "))
        }),
    }
}

pub fn start() {
    let first = Answer { start: true, all: true, since: host::clock(), ..Answer::default() };
    match save::Loader::new() {
        Ok(l) => FILES.with_borrow_mut(|f| {
            f.work = Some(Work::Variables(l));
            f.waiting.push_back((vec![], first));
        }),
        Err(e) => {
            // scripts without their variables would do damage, for example give everyone their first money again
            host::warn(&format!("the saved variables can't be read, so no script is loaded: {}. Look at plugins/Skript/variables", e.message()));
        }
    }
}
fn load(files: Vec<String>, answer: Answer) {
    FILES.with_borrow_mut(|f| f.waiting.push_back((files, answer)));
}

/// Goes on with loading. Call it every tick.
pub fn tick() {
    let until = host::clock() + SLICE;
    loop {
        let work = FILES.with_borrow_mut(|f| f.work.take());
        let next = match work {
            None => {
                let Some((files, answer)) = FILES.with_borrow_mut(|f| f.waiting.pop_front()) else { return };
                Some(begin(files, answer))
            }
            Some(w) => go_on(w, until),
        };
        FILES.with_borrow_mut(|f| f.work = next);
        if host::clock() >= until {
            return;
        }
    }
}
fn begin(files: Vec<String>, answer: Answer) -> Work {
    let files: Vec<String> = if answer.all { all_scripts().into_iter().filter(|f| !is_off(f)).collect() } else { files };
    let old: Vec<Rc<str>> = script::scripts().iter().map(|s| s.name.clone()).filter(|n| answer.all || files.iter().any(|f| **f == **n)).collect();
    old.iter().for_each(|n| stop(n));
    Work::Read(files.into(), vec![], answer)
}
/// Takes a script out of use.
fn stop(name: &str) {
    fire_in(name, Source::Unload);
    script::unload(name);
    let commands = FILES.with_borrow_mut(|f| f.commands.remove(name)).unwrap_or_default();
    commands.iter().for_each(|c| c.remove());
    events::wire(FILES.with_borrow(|f| f.damage));
}
fn go_on(work: Work, until: u64) -> Option<Work> {
    match work {
        Work::Variables(mut l) => match l.step(SLICE) {
            Ok(true) => None,
            Ok(false) => Some(Work::Variables(l)),
            Err(e) => {
                host::warn(&format!("the saved variables can't be read, so no script is loaded: {}", e.message()));
                FILES.with_borrow_mut(|f| f.waiting.clear());
                None
            }
        },
        Work::Read(mut files, mut done, answer) => {
            while let Some(f) = files.pop_front() {
                match gourd_plugin::read_bytes(&f) {
                    Ok(b) => {
                        // old editors on Windows save other letters
                        let text = String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().iter().map(|b| *b as char).collect());
                        let low = text.to_lowercase();
                        if ["last attacker", "vulnerable", "vincible", "god mode"].iter().any(|w| low.contains(w)) {
                            FILES.with_borrow_mut(|f| f.damage = true);
                        }
                        if ["idle", "afk"].iter().any(|w| low.contains(w)) {
                            crate::server::WATCH_IDLE.set(true);
                        }
                        done.push(Loading::new(&f, &text));
                    }
                    Err(e) => tell(&answer, &format!("&c{f} can't be read: {}", e.message())),
                }
                if host::clock() >= until {
                    return Some(Work::Read(files, done, answer));
                }
            }
            Some(Work::Understand(done.into(), vec![], answer))
        }
        Work::Understand(mut left, mut done, answer) => {
            while let Some(mut l) = left.pop_front() {
                if l.step() {
                    left.push_front(l);
                } else {
                    done.push(l.finish());
                }
                if host::clock() >= until {
                    return Some(Work::Understand(left, done, answer));
                }
            }
            complete(done, answer);
            None
        }
    }
}
fn complete(done: Vec<Rc<Script>>, answer: Answer) {
    for s in &done {
        let mut handles = vec![];
        for c in &s.commands {
            match register(c) {
                Ok(h) => handles.push(h),
                Err(e) => tell(&answer, &format!("&c{}: the command /{} can't be used: {}", s.name, c.name, e.message())),
            }
        }
        FILES.with_borrow_mut(|f| f.commands.insert(s.name.to_string(), handles));
    }
    events::wire(FILES.with_borrow(|f| f.damage));
    crate::run::reset_complaints();
    let (mut errors, mut warnings) = (0, 0);
    let mut lines = vec![];
    for s in &done {
        for p in &s.problems {
            *(if p.warning { &mut warnings } else { &mut errors }) += 1;
            lines.push(problem(&s.name, p));
        }
    }
    // chat has not much room
    for (i, l) in lines.iter().enumerate() {
        host::warn(&crate::text::uncolored(l));
        if answer.player.is_some() && i < 10 {
            tell_player(&answer, l);
        }
    }
    if lines.len() > 10 {
        tell_player(&answer, &format!("&7... and {} more, see the log of the server", lines.len() - 10));
    }
    let count = |f: fn(&Script) -> usize| done.iter().map(|s| f(s)).sum::<usize>();
    let what = match &done[..] {
        [one] if !answer.all => format!("{} loaded", one.name),
        all => format!("{} loaded", some(all.len(), "script")),
    };
    let time = host::clock().saturating_sub(answer.since);
    let mistakes = match (errors, warnings) {
        (0, 0) => "&a, no mistakes".to_owned(),
        (0, w) => format!("&e, {}", some(w, "warning")),
        (e, _) => format!("&c, {}", some(e, "mistake")),
    };
    let summary = format!("&a{what} in {time} ms: {}, {}, {}{mistakes}", some(count(|s| s.triggers.len()), "event"), some(count(|s| s.commands.len()), "command"), some(count(|s| s.functions.len()), "function"));
    if !(done.is_empty() && answer.start) {
        tell(&answer, &summary);
    }
    if answer.start && done.is_empty() {
        host::info("There are no scripts yet. Put files that end with .sk into plugins/Skript (with a big S, a folder called skript is another one), then use /skript reload");
    }
    for s in &done {
        fire_in(&s.name, Source::Load);
    }
    if answer.start {
        events::Shot::new().fire(Source::ServerStart);
    }
}
/// `welcome.sk, line 3: ...`
pub fn problem(file: &str, p: &Problem) -> String {
    let clean = |s: &str| crate::text::out(s);
    let color = if p.warning { "&e" } else { "&c" };
    let hint = p.hint.as_ref().map_or(String::new(), |h| format!(" &7({})", clean(h)));
    format!("{color}{}, line {}: {}{hint}", clean(file), p.line, clean(&p.text))
}
fn tell_player(a: &Answer, text: &str) {
    if let Some(p) = a.player.filter(|p| p.is_online()) {
        p.message(text);
    }
}
fn tell(a: &Answer, text: &str) {
    host::info(&crate::text::uncolored(&crate::text::from_game(text)));
    tell_player(a, text);
}

/// The arguments for Gourd. It completes names of players and simple words; the rest is read by the script.
pub fn pattern(c: &Command) -> (String, usize) {
    let mut out = c.name.clone();
    let mut n = 0;
    let mut args = if let [one] = &c.forms[..] { &one.args[..] } else { &[] };
    while let Some((first, rest)) = args.split_first() {
        let first = match first {
            Arg::Optional(inner) if rest.is_empty() => {
                args = inner;
                continue;
            }
            a => a,
        };
        let kind = match first {
            Arg::Value { ty, many: false, type_name, .. } if *ty == types::PLAYER && !type_name.contains("offline") => "player".to_owned(),
            Arg::Choice(all) if all.iter().all(|a| matches!(&a[..], [Arg::Word(w)] if w.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c)))) => {
                all.iter().filter_map(|a| if let [Arg::Word(w)] = &a[..] { Some(w.as_str()) } else { None }).collect::<Vec<_>>().join("|")
            }
            _ => break,
        };
        out += &format!(" [a{n}:{kind}]");
        n += 1;
        args = rest;
    }
    // more than was asked for gets the message of the script, too
    out += " [rest:text]";
    (out, n)
}
fn register(c: &Rc<Command>) -> Result<CommandHandle> {
    let (pattern, n) = pattern(c);
    let this = c.clone();
    let mut cmd = new_command(&pattern, move |ctx: &mut Ctx| {
        let mut typed: Vec<String> = (0..n).map(|i| ctx.text(&format!("a{i}"))).collect();
        typed.push(ctx.text("rest"));
        let typed = typed.join(" ");
        let player = ctx.player().ok();
        if let Some(answer) = guarded(|| this.run(player, typed.trim(), &this.name)) {
            answer.lines().for_each(|l| ctx.reply(l));
        }
    });
    for i in 0..=n {
        let this = c.clone();
        cmd.suggest(&if i < n { format!("a{i}") } else { "rest".into() }, move |ctx| {
            let typed: Vec<String> = (0..=i).map(|i| ctx.text(&if i < n { format!("a{i}") } else { "rest".into() })).collect();
            guarded(|| this.suggest(ctx.player().ok(), &typed.join(" ")))
        });
    }
    if !c.description.is_empty() {
        cmd.description(&c.description);
    }
    for a in &c.aliases {
        cmd.alias(a);
    }
    cmd.add()
}

// ---- /skript ----

pub fn command(ctx: &mut Ctx) -> Result {
    let (what, name) = (ctx.text("what"), ctx.text("name"));
    let name = name.trim();
    let player = ctx.player().ok();
    let answer = Answer { player, since: host::clock(), ..Answer::default() };
    let files = all_scripts();
    let everything = ["", "all", "scripts", "*"].contains(&name.to_lowercase().as_str());
    match what.as_str() {
        "reload" if everything => {
            ctx.reply("&7Loading all scripts...");
            load(vec![], Answer { all: true, ..answer });
        }
        "reload" => {
            let f = find_file(&files, name)?;
            if is_off(&f) {
                return Err(format!("{f} is turned off; use /skript enable {name}").into());
            }
            load(vec![f], answer);
        }
        "enable" | "disable" => {
            let on = what == "enable";
            let list = if name.eq_ignore_ascii_case("all") { files.iter().filter(|f| is_off(f) == on).cloned().collect() } else { vec![find_file(&files, name)?] };
            let mut done = vec![];
            for f in list {
                if is_off(&f) != on {
                    ctx.reply(format!("&7{f} is already {}", if on { "on" } else { "off" }));
                    continue;
                }
                let (folder, file) = f.rsplit_once('/').map_or(("", f.as_str()), |(a, b)| (a, b));
                let file = if on { file.trim_start_matches('-').to_owned() } else { format!("-{file}") };
                let new = if folder.is_empty() { file } else { format!("{folder}/{file}") };
                if is_off(&new) == on {
                    return Err(format!("the folder of {f} begins with -, which turns everything in it off; rename the folder").into());
                }
                if file_exists(&new) {
                    return Err(format!("there is already a file {new}").into());
                }
                write_file(&new, gourd_plugin::read_bytes(&f)?)?;
                gourd_plugin::delete_file(&f)?;
                if on {
                    done.push(new);
                } else {
                    stop(&f);
                    ctx.reply(format!("&e{f} is off now; the file is called {new}"));
                }
            }
            if !done.is_empty() {
                load(done, answer);
            }
        }
        "list" => {
            let on: Vec<&str> = files.iter().filter(|f| !is_off(f)).map(|f| f.as_str()).collect();
            let off: Vec<&str> = files.iter().filter(|f| is_off(f)).map(|f| f.as_str()).collect();
            let show = |l: &[&str]| if l.is_empty() { "none".to_owned() } else { l.join(", ") };
            ctx.reply(format!("&aOn ({}): &f{}", on.len(), show(&on)));
            ctx.reply(format!("&7Off ({}): {}", off.len(), show(&off)));
        }
        "info" if everything => {
            let n = crate::run::VARS.with_borrow(|v| v.len());
            ctx.reply(format!("&aSkript for Gourd {}", env!("CARGO_PKG_VERSION")));
            ctx.reply(format!("&7{} scripts, {n} variables, {} waiting, {:.1} ticks per second", script::scripts().len(), crate::run::waiting(), crate::server::tps()));
        }
        "info" => {
            let f = find_file(&files, name)?;
            let Some(s) = script::scripts().into_iter().find(|s| *s.name == f) else {
                return Err(format!("{f} is {}", if is_off(&f) { "turned off" } else { "not loaded; use /skript reload" }).into());
            };
            ctx.reply(format!("&a{f}&7: {}", some(s.problems.iter().filter(|p| !p.warning).count(), "mistake")));
            let list = |title: &str, all: Vec<String>| if all.is_empty() { None } else { Some(format!("&7{title}: &f{}", crate::text::out(&all.join(", ")))) };
            let lines = [
                list("Events", s.triggers.iter().map(|t| t.code.what.to_string()).collect()),
                list("Commands", s.commands.iter().map(|c| format!("/{}", c.name)).collect()),
                list("Functions", s.functions.iter().map(|f| format!("{}()", f.name)).collect()),
            ];
            lines.into_iter().flatten().for_each(|l| ctx.reply(l));
            s.problems.iter().take(10).for_each(|p| ctx.reply(problem(&s.name, p)));
        }
        _ => {
            for l in [
                "&6/skript reload [file]&7 - loads all scripts, or one, again",
                "&6/skript enable <file>&7, &6/skript disable <file>&7 - turns a script on or off",
                "&6/skript list&7 - which scripts there are",
                "&6/skript info [file]&7 - what is in a script",
            ] {
                ctx.reply(l);
            }
        }
    }
    let _ = read_file;
    Ok(())
}

/// The server stops.
pub fn stop_all() {
    events::Shot::new().fire(Source::ServerStop);
    events::Shot::new().fire(Source::Unload);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_files() {
        let files: Vec<String> = ["-old.sk", "shop.sk", "scripts/Welcome.sk", "a/x.sk", "b/x.sk"].map(String::from).into();
        assert_eq!(find_file(&files, "welcome").unwrap(), "scripts/Welcome.sk");
        assert_eq!(find_file(&files, "old").unwrap(), "-old.sk");
        assert_eq!(find_file(&files, "shop.sk").unwrap(), "shop.sk");
        assert_eq!(find_file(&files, "a/x").unwrap(), "a/x.sk");
        assert!(find_file(&files, "x").unwrap_err().contains("several"));
        assert!(find_file(&files, "shp").unwrap_err().contains("shop.sk"));
        assert!(find_file(&files, "").is_err());
        assert!(is_off("-old.sk") && is_off("-a/x.sk") && !is_off("a-b.sk") && !is_script("variables/x.sk") && is_script("A.SK"));
    }
    #[test]
    fn arguments_for_the_server() {
        let s = script::load_for_tests(
            "p.sk",
            "command /pay <player> <number>:\n\ttrigger:\n\t\tstop\ncommand /heal [<player>]:\n\ttrigger:\n\t\tstop\ncommand /mode [(on|off)]:\n\ttrigger:\n\t\tstop\ncommand /x [<player>] <text>:\n\ttrigger:\n\t\tstop",
        );
        assert!(s.problems.is_empty(), "{:?}", s.problems);
        let all: Vec<String> = s.commands.iter().map(|c| pattern(c).0).collect();
        assert_eq!(all, ["pay [a0:player] [rest:text]", "heal [a0:player] [rest:text]", "mode [a0:on|off] [rest:text]", "x [rest:text]"]);
    }
}
fn some(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}
