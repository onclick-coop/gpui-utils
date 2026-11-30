// A key that isn't an identifier once CamelCased panics in the macro.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { k: { "a b": ["x"] } } } }
fn main() {}
