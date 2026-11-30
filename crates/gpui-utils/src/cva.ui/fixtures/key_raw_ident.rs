// A raw identifier key r#type CamelCases to "R#type" and panics.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { k: { r#type: ["x"] } } } }
fn main() {}
