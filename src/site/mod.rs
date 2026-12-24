//! Makes `website/syntax.js`, the data of the website, from the table and from `examples/*.txt` beside this file.
//! After a change of either: `UPDATE_GUIDE=1 cargo test guide`
//!
//! The files with examples look like this. Which file an entry stands in, and in which order, doesn't matter.
//!
//! ```text
//! == effect heal entities = Heal
//! -- What the first example does.
//! command /heal:
//! 	trigger:
//! 		heal player
//! -- What the second one does.
//! ...
//! ```
//!
//! `effect heal entities` is the key: the kind, and the first pattern in its simplest form, see [`simplest`]. The tests name the
//! keys that have no examples yet. After `=` stands the title; without one the key is the title.
//! Things that aren't in the table (parts of a file, types) have their patterns after `| ` and their text after `: `.
use crate::guide::{known_name, readable};
use crate::names::distance;
use crate::syntax::{Row, Table};
use crate::types;
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, HashSet};

const FILES: [(&str, &str); 8] = [
    ("structures.txt", include_str!("examples/structures.txt")),
    ("events.txt", include_str!("examples/events.txt")),
    ("language.txt", include_str!("examples/language.txt")),
    ("players.txt", include_str!("examples/players.txt")),
    ("entities.txt", include_str!("examples/entities.txt")),
    ("items.txt", include_str!("examples/items.txt")),
    ("world.txt", include_str!("examples/world.txt")),
    ("text.txt", include_str!("examples/text.txt")),
];
const KINDS: [&str; 8] = ["structure", "event", "section", "effect", "condition", "expression", "function", "type"];

/// What the files with examples say about an entry.
#[derive(Default)]
struct Written {
    file: &'static str,
    /// Its place in the files.
    at: usize,
    title: String,
    patterns: Vec<&'static str>,
    doc: String,
    /// What it does, and the script.
    examples: Vec<(&'static str, String)>,
}
struct Entry {
    kind: &'static str,
    key: String,
    title: String,
    group: String,
    patterns: Vec<String>,
    doc: String,
    /// More about it, for the page.
    more: Vec<(&'static str, Json)>,
    examples: Vec<(&'static str, String)>,
    /// How the row looks where a script was understood, and words that it needs.
    used: Option<String>,
    words: Vec<String>,
}

/// The simplest way to write a pattern: without what can be left out, and with the first of several choices.
fn simplest(pattern: &str) -> String {
    fn go(chars: &mut std::str::Chars, depth: u32) -> String {
        let mut choices = vec![String::new()];
        while let Some(c) = chars.next() {
            match c {
                '(' => *choices.last_mut().unwrap() += &go(chars, depth + 1),
                '[' => drop(go(chars, depth + 1)),
                ')' | ']' if depth > 0 => break,
                '|' if depth > 0 => choices.push(String::new()),
                c => choices.last_mut().unwrap().push(c),
            }
        }
        // `load(e|ing|)`: nothing is the simplest
        if choices.last().unwrap().is_empty() { String::new() } else { choices.swap_remove(0) }
    }
    let text = go(&mut readable(pattern).replace("<.+>", "condition").replace("{_", "local ").replace("{-", "memory ").chars(), 0);
    // of `%items/players%` the first is enough
    let parts: Vec<&str> = text.split('%').enumerate().map(|(i, p)| if i % 2 == 1 { p.split('/').next().unwrap_or("") } else { p }).collect();
    parts.join(" ").split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").to_lowercase()
}

fn written() -> BTreeMap<String, Written> {
    let mut all: BTreeMap<String, Written> = BTreeMap::new();
    for (file, text) in FILES {
        let mut key = String::new();
        for (n, line) in text.lines().enumerate() {
            let place = format!("src/site/examples/{file}, line {}", n + 1);
            if let Some(head) = line.strip_prefix("== ") {
                let (k, title) = head.split_once(" = ").unwrap_or((head, ""));
                key = k.trim().to_owned();
                let w = Written { file, at: all.len(), title: title.trim().to_owned(), ..Written::default() };
                assert!(all.insert(key.clone(), w).is_none(), "{place}: \"{key}\" is there twice");
                continue;
            }
            let Some(w) = all.get_mut(&key) else {
                assert!(line.trim().is_empty(), "{place}: a line \"== kind name = Title\" must come first");
                continue;
            };
            if let Some(text) = line.strip_prefix("-- ") {
                w.examples.push((text.trim(), String::new()));
            } else if let Some((_, code)) = w.examples.last_mut() {
                *code += line.trim_end();
                code.push('\n');
            } else if let Some(p) = line.strip_prefix("| ") {
                w.patterns.push(p.trim_end());
            } else if let Some(d) = line.strip_prefix(": ") {
                w.doc = format!("{} {}", w.doc, d.trim()).trim().to_owned();
            } else {
                assert!(line.trim().is_empty(), "{place}: an example begins with \"-- What it does\"");
            }
        }
    }
    all.values_mut().flat_map(|w| &mut w.examples).for_each(|e| e.1 = e.1.trim_end().to_owned());
    all
}

/// Every entry in the order of the page, and what is written about things that don't exist.
fn entries() -> (Vec<Entry>, BTreeMap<String, Written>) {
    let t = Table::all();
    let mut written = written();
    let mut out: Vec<Entry> = vec![];
    let mut add = |kind: &'static str, row: &Row, used: Option<String>, more: Vec<(&'static str, Json)>| {
        let words = row.patterns.iter().flat_map(|p| p.words.clone().unwrap_or_default()).collect();
        let patterns: Vec<String> = row.patterns.iter().map(|p| readable(p.source)).collect();
        // "Events" is also a kind
        let group = if row.group == "Events" { "Inside an event" } else { row.group }.to_owned();
        out.push(Entry { kind, key: format!("{kind} {}", simplest(row.patterns[0].source)), title: String::new(), group, patterns, doc: row.doc.to_owned(), more, examples: vec![], used, words });
    };
    for r in &t.events {
        let knows: Vec<Json> = r.knows.iter().map(|k| json!([known_name(k), types_named(k.ty, k.many), k.settable])).collect();
        let mut more = vec![];
        if !knows.is_empty() {
            more.push(("knows", knows.into()));
        }
        if r.cancel {
            more.push(("cancel", true.into()));
        }
        add("event", &r.row, Some(format!("{r:?}")), more);
    }
    // the order of the headings in the guide
    t.notes.iter().for_each(|r| add("expression", r, None, vec![]));
    t.sections.iter().for_each(|r| add("section", &r.row, None, vec![]));
    for r in &t.effects {
        let run = matches!(r.effect, crate::syntax::Effect::Run(_));
        add("effect", &r.row, run.then(|| format!("{r:?}")), if r.body.is_some() { vec![("body", true.into())] } else { vec![] });
    }
    t.conditions.iter().for_each(|r| add("condition", &r.row, Some(format!("{r:?}")), vec![]));
    for r in &t.expressions {
        let mut more = vec![("gives", types_named(r.ty, r.many == crate::syntax::Many::Many).into())];
        if r.change.is_some() {
            more.push(("set", true.into()));
        }
        add("expression", &r.row, Some(format!("{r:?}")), more);
    }
    for f in &t.functions {
        out.push(Entry {
            kind: "function",
            key: format!("function {}", f.name.to_lowercase()),
            title: format!("{}()", f.name),
            group: "Functions".into(),
            patterns: vec![format!("{}({})", f.name, f.parameters)],
            doc: f.doc.into(),
            more: vec![("gives", types_named(f.ty, f.many).into())],
            examples: vec![],
            used: Some(format!("{f:?}")),
            words: vec![],
        });
    }
    // parts of a file and types are only written there
    let mut own: Vec<(usize, String)> = written.iter().filter(|w| !w.1.patterns.is_empty()).map(|w| (w.1.at, w.0.clone())).collect();
    own.sort();
    for (_, key) in own {
        let kind = if key.starts_with("type ") { "type" } else { "structure" };
        let group = if kind == "type" { "Types" } else { "Parts of a script" }.to_owned();
        let w = &written[&key];
        out.push(Entry { kind, title: String::new(), group, patterns: w.patterns.iter().map(|p| (*p).to_owned()).collect(), doc: w.doc.clone(), more: vec![], examples: vec![], used: None, words: vec![], key });
    }
    for e in &mut out {
        if let Some(w) = written.remove(&e.key) {
            e.examples = w.examples;
            if !w.title.is_empty() {
                e.title = w.title;
            }
        }
        if e.title.is_empty() {
            let name = e.key.split_once(' ').map_or("", |k| k.1);
            e.title = name[..1].to_uppercase() + &name[1..];
        }
    }
    // by group in the order they appear, and by kind in each
    let mut groups = vec!["Parts of a script".to_owned()];
    groups.extend(out.iter().map(|e| e.group.clone()));
    let place = |g: &String| groups.iter().position(|x| x == g);
    let kind = |k: &str| KINDS.iter().position(|x| *x == k);
    out.sort_by(|a, b| place(&a.group).cmp(&place(&b.group)).then(kind(a.kind).cmp(&kind(b.kind))));
    (out, written)
}
fn types_named(ty: types::Ty, many: bool) -> String {
    if !many {
        return ty.to_string();
    }
    if ty == types::ANY { "objects".into() } else { types::ALL.iter().filter(|t| t.0.has(ty)).map(|t| t.2).collect::<Vec<_>>().join(" or ") }
}

fn data() -> String {
    let mut lines = vec![];
    for e in entries().0 {
        let examples: Vec<Json> = e.examples.iter().map(|(text, code)| json!([text, code])).collect();
        let mut all = json!({ "id": e.key.replace(' ', "-"), "kind": e.kind, "title": e.title, "group": e.group, "patterns": e.patterns, "doc": e.doc, "examples": examples });
        e.more.into_iter().for_each(|(k, v)| all[k] = v);
        lines.push(all.to_string());
    }
    // every name of a type leads to its entry
    let names: serde_json::Map<String, Json> = types::ALL
        .iter()
        .flat_map(|t| [t.1, t.2].into_iter().chain(t.3.iter().copied()).map(|n| (n.to_owned(), t.1.into())))
        .chain([("object".into(), "object".into()), ("objects".into(), "object".into())])
        .collect();
    format!("// Made by `UPDATE_GUIDE=1 cargo test guide`. Don't change it by hand.\nwindow.TYPES = {};\nwindow.SYNTAX = [\n{},\n];\n", Json::from(names), lines.join(",\n"))
}

#[test]
fn website_guide_is_up_to_date() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/website/syntax.js");
    let new = data();
    if std::env::var_os("UPDATE_GUIDE").is_some() {
        std::fs::write(path, &new).unwrap();
    }
    let old = std::fs::read_to_string(path).unwrap_or_default().replace("\r\n", "\n");
    assert!(old == new, "website/syntax.js is out of date; run: UPDATE_GUIDE=1 cargo test guide");
}
#[test]
fn website_has_examples_of_everything() {
    let (all, unknown) = entries();
    let mut seen = HashSet::new();
    let twice: Vec<&str> = all.iter().filter(|e| !seen.insert(&e.key)).map(|e| &*e.key).collect();
    assert!(twice.is_empty(), "these keys belong to more than one row; the first patterns must differ:\n  {}", twice.join("\n  "));
    let few: Vec<&Entry> = all.iter().filter(|e| e.examples.len() < 2 || e.doc.is_empty()).collect();
    let mut say = String::new();
    if !few.is_empty() {
        say += "these need a text and at least 2 examples in src/site/examples (see src/site/mod.rs):\n";
        few.iter().for_each(|e| say += &format!("  == {}    has {}, pattern: {}\n", e.key, e.examples.len(), e.patterns[0]));
    }
    for (key, w) in &unknown {
        let near = few.iter().min_by_key(|e| distance(&e.key, key)).map_or(String::new(), |e| format!("; is it now \"{}\"?", e.key));
        say += &format!("examples/{}: nothing has the key \"{key}\"{near}\n", w.file);
    }
    assert!(say.is_empty(), "\n{say}");
    // types that the patterns name
    for t in types::ALL.iter().map(|t| t.1).chain(["object"]) {
        assert!(all.iter().any(|e| e.key == format!("type {t}")), "the type {t} has no entry in src/site/examples/structures.txt");
    }
}
/// They are understood without any mistake or warning, each one uses what it is for, and none is there twice.
#[test]
fn examples_on_the_website() {
    let mut bad = vec![];
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let mut n = 0;
    for e in entries().0 {
        for (text, code) in &e.examples {
            n += 1;
            let mut say = |what: String| bad.push(format!("{}: {text}\n{}\n  → {what}\n", e.key, code.replace('\t', "    ")));
            if code.is_empty() || text.is_empty() {
                say("empty".into());
                continue;
            }
            let s = crate::script::load_for_tests("text.sk", code);
            if !s.problems.is_empty() {
                say(s.problems.iter().map(|p| format!("line {}: {} ({})", p.line, p.text, p.hint.as_deref().unwrap_or(""))).collect::<Vec<_>>().join("\n  → "));
                continue;
            }
            let used = match &e.used {
                Some(u) => s.understood().contains(u),
                None => {
                    let low = code.to_lowercase();
                    e.words.is_empty() || crate::pattern::words(&low).any(|w| e.words.iter().any(|x| x == w))
                }
            };
            if !used {
                say("it doesn't use what it is an example of".into());
            }
            let plain: String = code.split_whitespace().collect();
            if let Some(other) = seen.insert(plain, e.key.clone()) {
                say(format!("the same example is at \"{other}\""));
            }
        }
    }
    assert!(bad.is_empty(), "{} of {n} examples:\n{}", bad.len(), bad.join("\n"));
}
#[test]
fn simplest_patterns() {
    assert_eq!(simplest("[the] (nearest|closest) %*entitytype% [[relative] to %-entity%]"), "nearest entitytype");
    assert_eq!(simplest("[script] (load|init|enabl)(e|ing|)"), "load");
    assert_eq!(simplest("[the] name[s] of %items/players%"), "name of items");
    assert_eq!(simplest("{_name}"), "local name");
}
/// The scripts in "Getting started" work, and its links lead to entries.
#[test]
fn getting_started_works() {
    let page = include_str!("../../website/start.html");
    let scripts: Vec<String> = page.split("<pre class=\"sk\">").skip(1).filter_map(|p| p.split("</pre>").next()).map(|p| p.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")).collect();
    assert!(scripts.len() > 4);
    for code in scripts {
        let problems = &crate::script::load_for_tests("start.sk", &format!("{code}\n")).problems;
        assert!(problems.is_empty(), "{problems:#?}\n{code}");
    }
    let ids: HashSet<String> = entries().0.iter().map(|e| e.key.replace(' ', "-")).collect();
    for link in page.split("href=\"index.html#").skip(1).filter_map(|p| p.split('"').next()) {
        assert!(ids.contains(link), "no entry for the link #{link}");
    }
}
