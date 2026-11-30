// A variant named class collides with the class prop.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { class: { a: ["x"] } } } }
fn main() {}
