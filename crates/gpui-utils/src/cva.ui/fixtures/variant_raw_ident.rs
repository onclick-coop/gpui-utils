// A variant named r#type panics building its type name.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { r#type: { a: ["x"] } } } }
fn main() {}
