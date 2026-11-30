// A variant named prop makes an enum Prop that collides with the imported Prop.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { prop: { a: ["x"] } } } }
fn main() {}
