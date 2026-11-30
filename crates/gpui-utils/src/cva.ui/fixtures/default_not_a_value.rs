// A default outside the variant's keys.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { s: { a: ["x"] } }, default_variants: { s: b } } }
fn main() {}
