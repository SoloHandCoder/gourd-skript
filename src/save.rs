//! Keeps variables on the disk.
//!
//! Every change is one line, and goes to the end of a file at the end of the tick, so a crash loses nothing. When that file
//! is big, a worker writes everything anew without the old values. `variables/current.json` says which files count; it is
//! replaced in one step, after all others are complete.
use crate::host;
use crate::run::VARS;
use crate::vars::RawVars;
use gourd_plugin::{Result, Worker, WorkerHandle, append_file, delete_file, list_files, read_file, start_worker, write_file};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;

/// `all-<number>-<part>.txt` hold everything up to a time, `new-<number>.txt` from `first` on what changed since then.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
struct Current {
    all: u32,
    parts: u32,
    first: u32,
}
const CURRENT: &str = "variables/current.json";
/// Files are limited to 32 MB.
const PART: usize = 12 << 20;
/// A file of changes is closed after so many bytes.
const LONGEST: usize = 8 << 20;

fn all_file(all: u32, part: u32) -> String {
    format!("variables/all-{all}-{part}.txt")
}
fn new_file(n: u32) -> String {
    format!("variables/new-{n}.txt")
}
fn number(path: &str) -> Option<u32> {
    path.strip_prefix("variables/new-")?.strip_suffix(".txt")?.parse().ok()
}

#[derive(Default)]
struct Saving {
    current: Current,
    /// Number of the file that changes go to.
    now: u32,
    size: usize,
    worker: Option<WorkerHandle>,
    /// What could not be written; it is tried again.
    left: String,
    broken: bool,
}
thread_local!(static SAVING: RefCell<Option<Saving>> = const { RefCell::new(None) });

/// Reads the files, a part in every tick.
pub struct Loader {
    current: Current,
    files: std::vec::IntoIter<String>,
    text: String,
    at: usize,
    last: u32,
    old: usize,
    broken: usize,
}
impl Loader {
    pub fn new() -> Result<Self> {
        let names: Vec<String> = list_files("variables").into_iter().map(|f| f.path).collect();
        let current: Current = if names.iter().any(|n| n == CURRENT) {
            serde_json::from_str(&read_file(CURRENT)?).map_err(|e| format!("{CURRENT} is damaged: {e}"))?
        } else {
            Current::default()
        };
        let mut logs: Vec<u32> = names.iter().filter_map(|n| number(n)).filter(|n| *n >= current.first).collect();
        logs.sort_unstable();
        let last = logs.last().copied().unwrap_or(current.first);
        let files: Vec<String> = (0..current.parts).map(|p| all_file(current.all, p)).chain(logs.iter().map(|n| new_file(*n))).collect();
        Ok(Self { current, files: files.into_iter(), text: String::new(), at: 0, last, old: logs.len(), broken: 0 })
    }
    /// Goes on for some milliseconds; true at the end.
    pub fn step(&mut self, ms: u64) -> Result<bool> {
        let start = host::clock();
        while host::clock() - start < ms {
            if self.at >= self.text.len() {
                let Some(f) = self.files.next() else {
                    self.finish();
                    return Ok(true);
                };
                // a crash can end a file in the middle of a letter
                self.text = String::from_utf8_lossy(&gourd_plugin::read_bytes(&f)?).into_owned();
                self.at = 0;
                continue;
            }
            let rest = &self.text[self.at..];
            let end = rest.char_indices().skip(20_000).find(|c| c.1 == '\n').map_or(rest.len(), |c| c.0 + 1);
            self.broken += VARS.with_borrow_mut(|v| v.replay(&rest[..end]));
            self.at += end;
        }
        Ok(false)
    }
    fn finish(&mut self) {
        if self.broken > 0 {
            host::warn(&format!("{} lines of the saved variables are damaged and were left out; the server crashed while it saved them", self.broken));
        }
        let n = VARS.with_borrow(|v| v.len());
        if n > 0 {
            host::info(&format!("{n} variables loaded"));
        }
        let now = self.last + 1;
        SAVING.with_borrow_mut(|s| *s = Some(Saving { current: self.current.clone(), now, ..Saving::default() }));
        if self.old > 0 {
            tidy();
        }
    }
}

/// Writes what changed in this tick.
pub fn flush() {
    let new = VARS.with_borrow_mut(|v| v.journal.as_mut().map(std::mem::take)).unwrap_or_default();
    let full = SAVING.with_borrow_mut(|s| {
        // not loaded yet: nothing may be overwritten
        let Some(s) = s else { return false };
        if new.is_empty() && s.left.is_empty() {
            return false;
        }
        s.left += &new;
        let name = new_file(s.now);
        while !s.left.is_empty() {
            // one very big tick in several pieces
            let end = if s.left.len() < PART { s.left.len() } else { s.left[..s.left.floor_char_boundary(PART)].rfind('\n').map_or(s.left.len(), |n| n + 1) };
            match append_file(&name, &s.left[..end]) {
                Ok(()) => {
                    s.left.drain(..end);
                    s.size += end;
                    if std::mem::take(&mut s.broken) {
                        host::info("variables are saved again");
                    }
                    if s.size > LONGEST && !s.left.is_empty() {
                        break;
                    }
                }
                Err(e) => {
                    if !std::mem::replace(&mut s.broken, true) {
                        host::warn(&format!("can't save variables, trying again: {}", e.message()));
                    }
                    break;
                }
            }
        }
        if s.size > LONGEST {
            s.now += 1;
            s.size = 0;
            return true;
        }
        false
    });
    if full {
        tidy();
    }
}
/// Lets a worker put all closed files into one.
fn tidy() {
    let job = SAVING.with_borrow(|s| s.as_ref().filter(|s| s.worker.is_none()).map(|s| (s.current.clone(), s.now)));
    let Some(job) = job else { return };
    match start_worker(tidy_worker, &job) {
        Ok(w) => {
            SAVING.with_borrow_mut(|s| s.as_mut().map(|s| s.worker = Some(w)));
            w.on_message(move |r: std::result::Result<Current, String>| {
                w.stop();
                SAVING.with_borrow_mut(|s| {
                    if let Some(s) = s {
                        s.worker = None;
                        match r {
                            Ok(c) => s.current = c,
                            Err(e) => host::warn(&format!("can't tidy up the saved variables; nothing is lost: {e}")),
                        }
                    }
                });
            });
        }
        Err(e) => host::warn(&format!("can't tidy up the saved variables; nothing is lost: {}", e.message())),
    }
}
/// Puts the files before `now` together.
fn tidy_worker(worker: Worker, (old, now): (Current, u32)) -> Result {
    let result = rewrite(&old, now).map_err(|e| e.message().to_owned());
    worker.main().send(&result)
}
fn rewrite(old: &Current, now: u32) -> Result<Current> {
    // this may be the second try after a crash in the middle
    let have = |n: &str| gourd_plugin::file_exists(n);
    let done: Current = if have(CURRENT) { serde_json::from_str(&read_file(CURRENT)?).map_err(|e| e.to_string())? } else { Current::default() };
    if done != *old && done.first >= now {
        return Ok(done);
    }
    let mut vars = RawVars::default();
    for p in 0..old.parts {
        vars.replay(&read_file(&all_file(old.all, p))?);
    }
    for n in (old.first..now).filter(|n| have(&new_file(*n))) {
        vars.replay(&String::from_utf8_lossy(&gourd_plugin::read_bytes(&new_file(n))?));
    }
    let mut new = Current { all: old.all + 1, parts: 0, first: now };
    let mut error = None;
    vars.write(PART, |part| {
        if let Err(e) = write_file(&all_file(new.all, new.parts), part) {
            error.get_or_insert(e);
        }
        new.parts += 1;
    });
    if let Some(e) = error {
        return Err(e);
    }
    write_file(CURRENT, serde_json::to_string(&new).unwrap_or_default())?;
    // from here on the old ones don't count
    for f in list_files("variables") {
        let old_part = f.path.strip_prefix("variables/all-").and_then(|p| p.split('-').next()?.parse::<u32>().ok()).is_some_and(|n| n != new.all);
        if old_part || number(&f.path).is_some_and(|n| n < now) {
            delete_file(&f.path)?;
        }
    }
    Ok(new)
}
