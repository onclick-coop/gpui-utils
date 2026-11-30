// A repeated key; a JS object keeps the last (cva returns "second").
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { s: { a: ["first"], b: ["sb"], a: ["second"] } } } }
fn main() {}
