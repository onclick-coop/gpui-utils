// className (cva's spelling) isn't a compound field.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { s: { a: ["x"] } }, compound_variants: [{ conditions: { s: a }, className: ["y"] }] } }
fn main() {}
