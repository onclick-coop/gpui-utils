// An unknown prop, as aCheekyInvalidProp in cva's tests.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { s: { a: ["x"] } } } }
fn main() { let _ = m::Props { nope: Prop::Is(1), ..Default::default() }; }
