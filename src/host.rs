//! What the language itself needs from the server. Tests run without one, so this has a small replacement for them.
#[cfg(target_arch = "wasm32")]
mod real {
    use std::cell::Cell;
    thread_local!(static START: Cell<Option<(u64, u64)>> = const { Cell::new(None) });

    /// Time that only goes forward, in milliseconds.
    pub fn clock() -> u64 {
        gourd_plugin::clock().as_millis() as u64
    }
    pub fn unix_ms() -> i64 {
        let now = clock();
        let (unix, at) = START.get().unwrap_or_else(|| {
            let s = (gourd_plugin::unix_time() * 1000, now);
            START.set(Some(s));
            s
        });
        (unix + now - at) as i64
    }
    /// A whole number, both ends included.
    pub fn random(from: i64, to: i64) -> i64 {
        if from >= to { from } else { gourd_plugin::random(from..=to) }
    }
    pub fn random_f64() -> f64 {
        gourd_plugin::random(0.0..1.0)
    }
    pub fn info(text: &str) {
        gourd_plugin::log!("{text}");
    }
    pub fn warn(text: &str) {
        gourd_plugin::warn!("{text}");
    }
    /// How much memory the plugin uses, in bytes.
    pub fn memory() -> usize {
        core::arch::wasm32::memory_size(0) * 65536
    }
}
#[cfg(not(target_arch = "wasm32"))]
mod fake {
    use std::cell::{Cell, RefCell};
    thread_local! {
        pub static LOG: RefCell<Vec<String>> = RefCell::default();
        static SEED: Cell<u64> = const { Cell::new(0x9E37_79B9_7F4A_7C15) };
    }
    pub fn clock() -> u64 {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
    }
    pub fn unix_ms() -> i64 {
        1_700_000_000_000
    }
    fn next() -> u64 {
        let mut x = SEED.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        SEED.set(x);
        x
    }
    pub fn random(from: i64, to: i64) -> i64 {
        if from >= to { from } else { from + (next() % (to - from + 1) as u64) as i64 }
    }
    pub fn random_f64() -> f64 {
        (next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn info(text: &str) {
        LOG.with_borrow_mut(|l| l.push(text.into()));
    }
    pub fn warn(text: &str) {
        info(&format!("warning: {text}"));
    }
    pub fn memory() -> usize {
        0
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub use fake::*;
#[cfg(target_arch = "wasm32")]
pub use real::*;
