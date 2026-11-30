// The key self becomes the enum variant Self.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { k: { self: ["x"] } } } }
fn main() {}
