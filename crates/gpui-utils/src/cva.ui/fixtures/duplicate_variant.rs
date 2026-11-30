// A variant declared twice.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { s: { a: ["x"] }, s: { b: ["y"] } } } }
fn main() {}
