// A variant named props makes an enum Props that collides with the Props struct.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { props: { a: ["x"] } } } }
fn main() {}
