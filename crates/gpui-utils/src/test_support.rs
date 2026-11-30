//! What every domain's tests share, built only for tests.
//!
//! - [`set_theme`]: the theme trybuild's cases compile against.
//! - [`upstream`]: the data the upstream scripts write (decision 2 in PLAN.md).

use std::path::PathBuf;
use std::sync::Once;

/// Points the macros at this crate's `tw.theme.json` through `GPUI_UTILS_TW_THEME`. trybuild
/// builds each case as its own crate, whose manifest dir has no theme, and the tests run on
/// parallel threads, so the variable is written once, before any case is built.
pub fn set_theme() {
    static ONCE: Once = Once::new();
    // SAFETY: the one write happens inside `call_once`, before this binary's first trybuild
    // run; every later caller waits for it, and nothing else in the tests writes the
    // environment.
    ONCE.call_once(|| unsafe { std::env::set_var("GPUI_UTILS_TW_THEME", concat!(env!("CARGO_MANIFEST_DIR"), "/tw.theme.json")) });
}

/// The command that writes the upstream data.
pub const UPSTREAM_COMMAND: &str = "vp run check (in scripts/)";

/// Where a domain's upstream data lives: `CARGO_TARGET_DIR`, or the workspace's `target/`.
pub fn upstream_path(domain: &str) -> PathBuf {
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target")));
    target.join("upstream").join(format!("{domain}.json"))
}

/// A domain's upstream data as JSON. Fails, naming the command to run, when it hasn't been
/// written, so an upstream test never passes by skipping.
pub fn upstream(domain: &str) -> serde_json::Value {
    let path = upstream_path(domain);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("{} is missing; run `{UPSTREAM_COMMAND}` to fetch upstream and write it", path.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("{} isn't valid JSON ({error}); run `{UPSTREAM_COMMAND}` again", path.display()))
}
