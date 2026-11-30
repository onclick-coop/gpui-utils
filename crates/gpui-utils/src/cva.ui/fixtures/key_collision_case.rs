// "ghost-rose" and "ghost_rose" both CamelCase to GhostRose; in JS they are two keys.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { k: { "ghost-rose": ["a"], "ghost_rose": ["b"] } } } }
fn main() {}
