// An unknown Tailwind class in a compound's class_name.
use gpui_utils::cva::{Prop, cva};
cva! { #[tailwind] pub mod m { variants: { s: { a: ["flex"] } }, compound_variants: [{ conditions: { s: a }, class_name: ["bg-nope-500"] }] } }
fn main() {}
