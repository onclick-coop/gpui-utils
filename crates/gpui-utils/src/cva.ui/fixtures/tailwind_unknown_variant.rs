// An unknown Tailwind class in a variant.
use gpui_utils::cva::{Prop, cva};
cva! { #[tailwind] pub mod m { variants: { s: { a: ["hover:bogus-9"] } } } }
fn main() {}
