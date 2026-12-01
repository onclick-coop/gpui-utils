//! The logic behind gpui-utils' `tw!` and `cva!` macros, as a plain library: a proc-macro
//! crate can only export macros, so the parsers live here, where the macros, tests, and
//! scripts can all call them.
//!
//! - [`tw`]: a Tailwind class string into GPUI style calls, with the theme in [`tw::tokens`].
//! - [`cva`]: a class-variance-authority config, parsed and checked.
//! - [`routes`]: a `routes!` config, parsed and checked.

pub mod cva;
pub mod routes;
pub mod tw;
