//! Variables: a tree, because `{homes::bob::x}` is part of the lists `{homes::*}` and `{homes::bob::*}`.
use crate::value::Value;
use serde_json::{Value as Json, json};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::rc::Rc;

/// A part of a name. Numbers come in the order of their size, not of their digits.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Key(Rc<str>);
impl Ord for Key {
    fn cmp(&self, o: &Self) -> Ordering {
        natural(&self.0, &o.0)
    }
}
impl PartialOrd for Key {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
/// Compares text so that `x2` comes before `x10` and `-3` before `2`.
pub fn natural(a: &str, b: &str) -> Ordering {
    let number = |s: &str| {
        let ok = s.bytes().all(|c| c.is_ascii_digit() || c == b'.' || c == b'-') && s.bytes().any(|c| c.is_ascii_digit());
        if ok { s.parse::<f64>().ok() } else { None }
    };
    match (number(a), number(b)) {
        (Some(x), Some(y)) => return x.total_cmp(&y).then_with(|| a.cmp(b)),
        (Some(_), None) => return Ordering::Less,
        (None, Some(_)) => return Ordering::Greater,
        _ => {}
    }
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0, 0);
    while i < x.len() && j < y.len() {
        if x[i].is_ascii_digit() && y[j].is_ascii_digit() {
            let run = |s: &[u8], from: usize| {
                let end = s[from..].iter().position(|c| !c.is_ascii_digit()).map_or(s.len(), |n| from + n);
                let start = s[from..end].iter().position(|c| *c != b'0').map_or(end, |n| from + n);
                (start, end)
            };
            let ((s, e), (t, f)) = (run(x, i), run(y, j));
            let order = (e - s).cmp(&(f - t)).then_with(|| x[s..e].cmp(&y[t..f]));
            if order != Ordering::Equal {
                return order;
            }
            (i, j) = (e, f);
        } else if x[i] != y[j] {
            return x[i].cmp(&y[j]);
        } else {
            i += 1;
            j += 1;
        }
    }
    (x.len() - i).cmp(&(y.len() - j)).then_with(|| a.cmp(b))
}

#[derive(Default, Debug, Clone)]
struct Node {
    value: Option<Value>,
    list: BTreeMap<Key, Node>,
}
impl Node {
    fn is_empty(&self) -> bool {
        self.value.is_none() && self.list.is_empty()
    }
    fn size(&self) -> usize {
        self.list.values().map(|n| n.value.is_some() as usize + n.size()).sum()
    }
    fn find(&self, path: &str) -> Option<&Node> {
        path.split("::").try_fold(self, |n, p| n.list.get(&Key(p.into())))
    }
    fn change(&mut self, path: &str, f: &mut dyn FnMut(&mut Node)) {
        let (first, rest) = path.split_once("::").map_or((path, None), |(a, b)| (a, Some(b)));
        let key = Key(first.into());
        let n = self.list.entry(key.clone()).or_default();
        match rest {
            Some(r) => n.change(r, f),
            None => f(n),
        }
        if n.is_empty() {
            self.list.remove(&key);
        }
    }
}

/// Names are given without `{}`, `_` and `::*`, in lower case.
#[derive(Default, Debug, Clone)]
pub struct Vars {
    root: Node,
    /// Changes that aren't saved yet, one JSON line each. `None` for variables that are never saved.
    pub journal: Option<String>,
    count: usize,
}
/// Longer names are cut into more parts than anyone needs.
const DEEPEST: usize = 60;

impl Vars {
    pub fn saved() -> Self {
        Self { journal: Some(String::new()), ..Self::default() }
    }
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.root.find(name)?.value.as_ref()
    }
    pub fn set(&mut self, name: &str, v: Option<Value>) {
        if name.matches("::").count() > DEEPEST {
            return;
        }
        self.log(name, false, v.as_ref());
        self.set_quietly(name, v);
    }
    fn set_quietly(&mut self, name: &str, v: Option<Value>) {
        let mut v = v;
        if v.is_none() && self.root.find(name).is_none() {
            return;
        }
        let mut change = 0;
        self.root.change(name, &mut |n| {
            change = v.is_some() as isize - n.value.is_some() as isize;
            n.value = v.take();
        });
        self.count = self.count.saturating_add_signed(change);
    }
    /// The values of a list with their indices, in order.
    /// How many values a list and the lists in it have.
    pub fn deep_size(&self, name: &str) -> usize {
        self.root.find(name).map_or(0, Node::size)
    }
    pub fn list(&self, name: &str) -> Vec<(Rc<str>, Value)> {
        let Some(n) = self.root.find(name) else { return vec![] };
        n.list.iter().filter_map(|(k, n)| Some((k.0.clone(), n.value.clone()?))).collect()
    }
    /// Indices, also of lists in the list.
    pub fn indices(&self, name: &str) -> Vec<Rc<str>> {
        self.root.find(name).map(|n| n.list.keys().map(|k| k.0.clone()).collect()).unwrap_or_default()
    }
    pub fn has_list(&self, name: &str) -> bool {
        self.root.find(name).is_some_and(|n| !n.list.is_empty())
    }
    pub fn delete_list(&mut self, name: &str) {
        if !self.has_list(name) {
            return;
        }
        self.log(name, true, None);
        self.delete_quietly(name);
    }
    fn delete_quietly(&mut self, name: &str) {
        fn size(n: &Node) -> usize {
            n.list.values().map(|c| c.value.is_some() as usize + size(c)).sum()
        }
        let mut gone = 0;
        self.root.change(name, &mut |n| {
            gone = size(n);
            n.list.clear();
        });
        self.count -= gone.min(self.count);
    }
    /// Adds to the end of a list: at the first free number.
    pub fn add(&mut self, name: &str, values: impl IntoIterator<Item = Value>) {
        let used = self.indices(name).iter().filter_map(|i| i.parse::<u64>().ok()).collect::<std::collections::HashSet<_>>();
        let mut n = 1;
        for v in values {
            while used.contains(&n) {
                n += 1;
            }
            self.set(&format!("{name}::{n}"), Some(v));
            n += 1;
        }
    }
    pub fn len(&self) -> usize {
        self.count
    }

    fn log(&mut self, name: &str, list: bool, v: Option<&Value>) {
        let Some(j) = &mut self.journal else { return };
        // {-name} is only for this run
        if name.starts_with('-') {
            return;
        }
        let v = v.and_then(Value::save);
        j.push_str(&entry(name, list, v.as_ref()));
    }
    /// Runs the lines of a journal again. Broken lines, which a crash can leave behind, are skipped.
    pub fn replay(&mut self, lines: &str) -> usize {
        let mut broken = 0;
        for l in lines.lines().filter(|l| !l.is_empty()) {
            let Ok(Json::Array(e)) = serde_json::from_str::<Json>(l) else {
                broken += 1;
                continue;
            };
            match (e.first().and_then(Json::as_str), e.get(1)) {
                (Some(name), Some(v)) => {
                    if let Some(v) = Value::load(v) {
                        self.set_quietly(name, Some(v));
                    } else {
                        broken += 1;
                    }
                }
                (Some(name), None) => match name.strip_suffix("::*") {
                    Some(list) => self.delete_quietly(list),
                    None => self.set_quietly(name, None),
                },
                _ => broken += 1,
            }
        }
        broken
    }
}
fn entry(name: &str, list: bool, v: Option<&Json>) -> String {
    let mut l = match v {
        Some(v) => json!([name, v]).to_string(),
        None if list => json!([format!("{name}::*")]).to_string(),
        None => json!([name]).to_string(),
    };
    l.push('\n');
    l
}

/// The same tree, but with what is in the files instead of values. Workers tidy up with it.
#[derive(Default)]
pub struct RawVars(BTreeMap<String, Json>);
impl RawVars {
    pub fn replay(&mut self, lines: &str) {
        for l in lines.lines() {
            let Ok(Json::Array(mut e)) = serde_json::from_str::<Json>(l) else { continue };
            let Some(name) = e.first().and_then(Json::as_str).map(str::to_owned) else { continue };
            if e.len() > 1 {
                self.0.insert(name, e.swap_remove(1));
            } else if let Some(list) = name.strip_suffix('*') {
                let gone: Vec<String> = self.0.range(list.to_owned()..).take_while(|(k, _)| k.starts_with(list)).map(|(k, _)| k.clone()).collect();
                gone.iter().for_each(|g| drop(self.0.remove(g)));
            } else {
                self.0.remove(&name);
            }
        }
    }
    /// Everything, in parts of at most about this size.
    pub fn write(&self, size: usize, mut part: impl FnMut(&str)) {
        let mut out = String::new();
        for (k, v) in &self.0 {
            out += &entry(k, false, Some(v));
            if out.len() >= size {
                part(&out);
                out.clear();
            }
        }
        if !out.is_empty() {
            part(&out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn show(v: &Vars, list: &str) -> String {
        v.list(list).iter().map(|(k, v)| format!("{k}={}", v.show())).collect::<Vec<_>>().join(" ")
    }
    #[test]
    fn lists() {
        let mut v = Vars::default();
        v.add("a", [1.0.into(), 2.0.into(), 3.0.into()]);
        assert_eq!(show(&v, "a"), "1=1 2=2 3=3");
        v.set("a::2", None);
        v.add("a", [9.0.into(), 10.0.into()]);
        assert_eq!(show(&v, "a"), "1=1 2=9 3=3 4=10");
        v.set("a", Some(5.0.into()));
        v.delete_list("a");
        assert_eq!((show(&v, "a").as_str(), v.get("a").unwrap().num(), v.len()), ("", Some(5.0), 1));
    }
    #[test]
    fn lists_in_lists() {
        let mut v = Vars::default();
        v.set("homes::bob::spawn", Some(1.0.into()));
        v.set("homes::bob", Some(2.0.into()));
        v.set("homes::amy::x", Some(3.0.into()));
        assert_eq!(show(&v, "homes"), "bob=2");
        assert_eq!(v.indices("homes").len(), 2);
        v.set("homes::bob::spawn", None);
        assert_eq!(show(&v, "homes"), "bob=2");
        v.delete_list("homes");
        assert!(v.len() == 0 && v.root.list.is_empty());
    }
    #[test]
    fn order() {
        let mut v = Vars::default();
        for k in ["10", "2", "-1", "1.5", "b", "a10", "a9"] {
            v.set(&format!("x::{k}"), Some(0.0.into()));
        }
        assert_eq!(v.indices("x").join(" "), "-1 1.5 2 10 a9 a10 b");
    }
    #[test]
    fn journal() {
        let mut v = Vars::saved();
        v.set("a::b", Some("x\ny \"".into()));
        v.set("a::c", Some(5.0.into()));
        v.set("-temp", Some(5.0.into()));
        v.set("a::c", None);
        v.set("l", Some(true.into()));
        v.add("l", [1.0.into(), 2.0.into()]);
        v.delete_list("l");
        let j = v.journal.clone().unwrap();
        assert!(!j.contains("temp"));
        let mut w = Vars::saved();
        assert_eq!(w.replay(&format!("{j}[\"torn")), 1);
        assert_eq!((w.len(), show(&w, "a")), (2, "b=x\ny \"".into()));
        assert_eq!(w.journal.as_deref(), Some(""));
        // tidied up it is the same
        let (mut raw, mut out) = (RawVars::default(), String::new());
        raw.replay(&j);
        raw.write(10, |p| out += p);
        let mut w = Vars::default();
        assert_eq!(w.replay(&out), 0);
        assert_eq!((w.len(), show(&w, "a")), (2, "b=x\ny \"".into()));
    }
    #[test]
    fn endless_names() {
        let mut v = Vars::default();
        v.set(&"a::".repeat(100_000), Some(1.0.into()));
        assert_eq!(v.len(), 0);
    }
}
