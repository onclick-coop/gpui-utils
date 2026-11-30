// The empty key panics in the macro; in JS it's a valid key.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { k: { "": ["x"] } } } }
fn main() {}
