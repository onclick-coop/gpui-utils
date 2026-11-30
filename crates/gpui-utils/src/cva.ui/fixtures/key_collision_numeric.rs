// The numeric key 0 and the key V0 both become V0.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { k: { 0: ["a"], V0: ["b"] } } } }
fn main() {}
