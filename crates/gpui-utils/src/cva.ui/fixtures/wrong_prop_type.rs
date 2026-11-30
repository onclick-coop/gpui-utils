// A bool variant takes Prop<bool>, not a string.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { d: { true: ["t"], false: ["f"] } } } }
fn main() { let _ = m::Props { d: Prop::Is("true"), ..Default::default() }; }
