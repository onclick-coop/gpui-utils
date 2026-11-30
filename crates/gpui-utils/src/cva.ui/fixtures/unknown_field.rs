// defaultVariants (cva's spelling) isn't a field.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { s: { a: ["x"] } }, defaultVariants: { s: a } } }
fn main() {}
