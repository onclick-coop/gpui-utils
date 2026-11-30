//! `tsx!`: TSX-like markup that expands to GPUI builder calls, with props from
//! `#[derive(Props)]`. The macro lives in `gpui-utils-macros`; this module holds its tests.

pub use gpui_utils_macros::tsx;

#[cfg(test)]
#[path = "tsx.test.rs"]
mod tests;

#[cfg(test)]
#[path = "tsx.fixtures.test.rs"]
mod fixtures_tests;

#[cfg(test)]
#[path = "tsx.swc.test.rs"]
mod swc_tests;

#[cfg(test)]
#[path = "tsx.typescript.test.rs"]
mod typescript_tests;

#[cfg(test)]
#[path = "tsx.vue.test.rs"]
mod vue_tests;

#[cfg(test)]
#[path = "tsx.vue_core.test.rs"]
mod vue_core_tests;

#[cfg(test)]
#[path = "tsx.upstream.test.rs"]
mod upstream_tests;
