//! The design tokens `tw!` resolves, read at compile time from the calling crate's
//! `tw.theme.json` (or the file `GPUI_UTILS_TW_THEME` names). Each app generates its own
//! theme from its CSS, so class names and values come from the app, not from this crate.

use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

/// A fluid value: from `from` px at viewport `from_width` to `to` px at `to_width`.
pub type Fluid = [f32; 4];

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct FluidText {
    pub size: Fluid,
    pub leading: Fluid,
}

#[derive(Deserialize)]
#[serde(default)]
pub struct Theme {
    /// The spacing step numeric classes multiply (`p-4`); without one they're invalid.
    pub spacing: Option<f32>,
    pub rem: f32,
    pub colors: HashMap<String, [f32; 4]>,
    pub spacings: HashMap<String, f32>,
    pub radii: HashMap<String, f32>,
    /// Each text size with its line height as a ratio.
    pub texts: HashMap<String, [f32; 2]>,
    pub weights: HashMap<String, f32>,
    pub fonts: HashMap<String, Vec<String>>,
    pub breakpoints: HashMap<String, f32>,
    pub durations: HashMap<String, f32>,
    pub easings: HashMap<String, [f32; 4]>,
    /// Every theme variable with its value resolved, for classes such as `text-(--x)`.
    pub vars: HashMap<String, String>,
    pub fluid_spacings: HashMap<String, Fluid>,
    pub fluid_texts: HashMap<String, FluidText>,
    /// The viewport width fluid values assume before the first render records one.
    pub default_width: f32,
    /// CSS's `ch` for each bundled font family at each weight: the advance of "0" as a share
    /// of the em.
    pub ch: HashMap<String, HashMap<String, f32>>,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            spacing: None,
            rem: 16.,
            colors: HashMap::new(),
            spacings: HashMap::new(),
            radii: HashMap::new(),
            texts: HashMap::new(),
            weights: HashMap::new(),
            fonts: HashMap::new(),
            breakpoints: HashMap::new(),
            durations: HashMap::new(),
            easings: HashMap::new(),
            vars: HashMap::new(),
            fluid_spacings: HashMap::new(),
            fluid_texts: HashMap::new(),
            ch: HashMap::new(),
            default_width: 1440.,
        }
    }
}

/// The theme file's path, for the expansion's `include_bytes!` so edits rebuild callers.
pub fn path() -> PathBuf {
    if let Some(path) = OVERRIDE_PATH.with(|cell| cell.borrow().clone()) {
        return path;
    }
    if let Ok(path) = std::env::var("GPUI_UTILS_TW_THEME") {
        return PathBuf::from(path);
    }
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    PathBuf::from(dir).join("tw.theme.json")
}

thread_local! {
    /// A theme set by `with_theme`, which the parser reads instead of the file's.
    static OVERRIDE: std::cell::Cell<Option<&'static Theme>> = const { std::cell::Cell::new(None) };
    static OVERRIDE_PATH: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Reads and parses a theme file.
pub fn load(path: &std::path::Path) -> Result<Theme, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("tw!: can't read the theme at {}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("tw!: bad theme at {}: {error}", path.display()))
}

/// The theme the parser reads: one set by `with_theme`, or else the calling crate's file,
/// read once per compilation.
pub fn theme() -> &'static Theme {
    if let Some(theme) = OVERRIDE.with(|cell| cell.get()) {
        return theme;
    }
    static THEME: OnceLock<Theme> = OnceLock::new();
    THEME.get_or_init(|| load(&path()).unwrap_or_else(|message| panic!("{message}")))
}

/// Runs `f` with the parser reading `theme` (from the file at `path`), for `tw!`'s `theme =`
/// option and for tests that check classes against a theme of their own.
pub fn with_theme<R>(theme: Theme, path: PathBuf, f: impl FnOnce() -> R) -> R {
    let theme: &'static Theme = Box::leak(Box::new(theme));
    let previous = OVERRIDE.with(|cell| cell.replace(Some(theme)));
    let previous_path = OVERRIDE_PATH.with(|cell| cell.replace(Some(path)));
    let result = f();
    OVERRIDE.with(|cell| cell.set(previous));
    OVERRIDE_PATH.with(|cell| *cell.borrow_mut() = previous_path);
    result
}
