// primary and Primary both become Primary.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { k: { primary: ["a"], Primary: ["b"] } } } }
fn main() {}
