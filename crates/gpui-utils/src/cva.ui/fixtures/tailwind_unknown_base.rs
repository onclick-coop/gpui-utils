// An unknown Tailwind class fails in #[tailwind] mode.
use gpui_utils::cva::{Prop, cva};
cva! { #[tailwind] pub mod m { base: ["flex not-a-class"] } }
fn main() {}
