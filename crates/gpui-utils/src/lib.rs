//! Typed GPUI helpers that mirror web tools: `tw!` for Tailwind classes, `cva!` for
//! class-variance-authority, and `query` for TanStack Query.

// The macros write `::gpui_utils::` paths; this lets them resolve inside the crate's own tests.
extern crate self as gpui_utils;

pub use gpui;
pub use gpui_utils_macros::{Props, cva, routes, tsx, tw, tw_class, tw_color};

pub mod cva;
pub mod props;
#[cfg(feature = "query")]
pub mod query;
pub mod reactive;
pub mod router;
#[cfg(test)]
mod test_support;
pub mod tsx;
pub mod tw;
