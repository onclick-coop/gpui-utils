// A float key isn't accepted.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { k: { 1.5: ["x"] } } } }
fn main() {}
