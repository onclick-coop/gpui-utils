// A compound condition value outside the variant's keys.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { s: { a: ["x"] } }, compound_variants: [{ conditions: { s: b }, class: ["y"] }] } }
fn main() {}
