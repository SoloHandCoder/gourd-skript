//! Makes `docs/SYNTAX.md` from the table. After a change of the table: `UPDATE_GUIDE=1 cargo test guide`
use crate::syntax::{Known, Row, Table};
use std::collections::BTreeMap;
use std::fmt::Write;

/// A pattern the way people read it best: without the parts that only the parser needs.
pub fn readable(p: &str) -> String {
    let mut out = String::new();
    let mut rest = p;
    let forms = [("{is}", "is"), ("{has}", "has"), ("{can}", "can"), ("{does}", "does"), ("{was}", "was"), ("{will}", "will")];
    while let Some(c) = rest.chars().next() {
        if let Some((from, to)) = forms.iter().find(|f| rest.starts_with(f.0)) {
            out += to;
            rest = &rest[from.len()..];
            continue;
        }
        if c == '%' {
            if let Some(end) = rest[1..].find('%') {
                let slot = rest[1..=end].trim_start_matches(['-', '*', '~']);
                write!(out, "%{slot}%").unwrap();
                rest = &rest[end + 2..];
                continue;
            }
        }
        // `down:` before a choice is a mark for the code
        let spaces = out.ends_with(['(', '|']);
        let word = rest.find(|c: char| !(c.is_ascii_alphanumeric() || spaces && c == ' ')).unwrap_or(0);
        let at_start = out.is_empty() || out.ends_with(['(', '[', '|', ' ', ']']);
        if at_start && rest[word..].starts_with(':') && !rest[word..].starts_with("::") {
            rest = &rest[word + 1..];
            continue;
        }
        if c == '\\' {
            rest = &rest[1..];
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    for (a, b) in [("[ ]", " "), ("(-| )", " "), ("[(-| )]", " "), ("[-]", ""), ("[( |-)]", " "), ("( effect)", "effect"), ("  ", " ")] {
        out = out.replace(a, b);
    }
    out.trim().to_owned()
}
fn patterns(row: &Row) -> String {
    row.patterns.iter().map(|p| readable(p.source)).collect::<Vec<_>>().join("\n")
}
/// How to write what an event knows. A word alone could also mean a type, such as `block`.
pub fn known_name(k: &Known) -> String {
    if ["world", "block", "item", "entity", "location"].contains(&k.names[0]) { format!("event-{}", k.names[0]) } else { k.names[0].to_owned() }
}
fn knows(all: &[Known]) -> String {
    let one = |k: &Known| {
        let mut s = format!("`{}`", known_name(k));
        if k.settable {
            s += " (can be changed)";
        }
        s
    };
    // names with odd words are for the code alone
    all.iter().map(one).collect::<Vec<_>>().join(", ")
}
fn entry(out: &mut String, row: &Row, more: &str) {
    write!(out, "\n**{}**{more}\n\n```\n{}\n```\n", row.doc.trim_end_matches('.'), patterns(row)).unwrap();
    if !row.example.is_empty() {
        write!(out, "\nExample:\n\n```skript\n{}\n```\n", row.example.replace("    ", "\t")).unwrap();
    }
}

pub fn guide() -> String {
    let t = Table::all();
    // groups in the order of the table; each has parts
    let mut groups: Vec<&str> = vec![];
    let mut texts: BTreeMap<(usize, usize), String> = BTreeMap::new();
    let parts = ["", "Things to do", "Conditions", "Values", "Functions"];
    let mut events = String::new();
    let mut event_group = "";
    for e in t.events.iter().filter(|e| !e.row.group.is_empty()) {
        if e.row.group != event_group {
            event_group = e.row.group;
            write!(events, "\n### {event_group}\n").unwrap();
        }
        let mut more = String::new();
        if !e.knows.is_empty() {
            write!(more, "  \nKnows {}.", knows(&e.knows)).unwrap();
        }
        if e.cancel {
            more += " Can be cancelled.";
        }
        entry(&mut events, &e.row, &more);
    }
    let mut add = |row: &'static Row, part: usize, more: &str| {
        let g = groups.iter().position(|g| *g == row.group).unwrap_or_else(|| {
            groups.push(row.group);
            groups.len() - 1
        });
        entry(texts.entry((g, part)).or_default(), row, more);
    };
    t.notes.iter().for_each(|r| add(r, 0, ""));
    t.sections.iter().for_each(|r| add(&r.row, 0, ""));
    t.effects.iter().for_each(|r| add(&r.row, 1, if r.body.is_some() { " (lines below it can change it)" } else { "" }));
    t.conditions.iter().for_each(|r| add(&r.row, 2, ""));
    t.expressions.iter().for_each(|r| add(&r.row, 3, if r.change.is_some() { " (can be changed)" } else { "" }));
    let mut out = String::from("\n## Events\n\nAll of them can begin with `on`, and end with `with priority ...`, which means nothing here.\n");
    out += &events;
    for (g, name) in groups.iter().enumerate() {
        write!(out, "\n## {}\n", name).unwrap();
        for (p, title) in parts.iter().enumerate() {
            let Some(text) = texts.get(&(g, p)) else { continue };
            if !title.is_empty() {
                write!(out, "\n### {name}: {}\n", title.to_lowercase()).unwrap();
            }
            out += text;
        }
    }
    out += "\n## Functions that are always there\n\n| Function | Gives | What it does | Example |\n|---|---|---|---|\n";
    for f in &t.functions {
        writeln!(out, "| `{}({})` | {} | {} | `{}` |", f.name, f.parameters, f.ty, f.doc, f.example).unwrap();
    }
    let titles: Vec<&str> = std::iter::once("Events").chain(groups.iter().copied()).chain(["Functions that are always there"]).collect();
    let anchor = |t: &str| t.to_lowercase().chars().filter(|c| c.is_alphanumeric() || " -".contains(*c)).collect::<String>().replace(' ', "-");
    let contents: String = titles.iter().map(|t| format!("- [{t}](#{})\n", anchor(t))).collect();
    include_str!("guide.md").replace("{{CONTENTS}}", contents.trim_end()).replace("{{TABLE}}", out.trim_end())
}

#[test]
fn guide_is_up_to_date() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/SYNTAX.md");
    let new = guide();
    if std::env::var_os("UPDATE_GUIDE").is_some() {
        std::fs::write(path, &new).unwrap();
    }
    let old = std::fs::read_to_string(path).unwrap_or_default().replace("\r\n", "\n");
    assert!(old == new, "docs/SYNTAX.md is out of date; run: UPDATE_GUIDE=1 cargo test guide");
}
#[test]
fn guide_is_readable() {
    assert_eq!(readable("[the] (nearest|closest) %*entitytype% [[relative] to %-entity%]"), "[the] (nearest|closest) %entitytype% [[relative] to %entity%]");
    assert_eq!(readable("(down:round[ed] down|up:round[ed] up) %numbers%"), "(round[ed] down|round[ed] up) %numbers%");
    assert_eq!(readable("(north east:north[ ]east|north:north) x"), "(north east|north) x");
    assert_eq!(readable("%objects%[ ]not:!=[ ]%objects%"), "%objects% != %objects%");
    assert_eq!(readable("%items% {is} [a] white[ ]list"), "%items% is [a] white list");
}
/// Scripts in the texts work.
#[test]
fn examples_in_the_texts() {
    for (name, text) in [("guide.md", include_str!("guide.md")), ("README.md", include_str!("../README.md"))] {
        let parts: Vec<&str> = text.split("```skript\n").skip(1).filter_map(|p| p.split("```").next()).collect();
        assert!(!parts.is_empty());
        for p in parts {
            let s = crate::script::load_for_tests("text.sk", p);
            assert!(s.problems.is_empty(), "{name}: {:#?}\n{p}", s.problems);
        }
    }
}
