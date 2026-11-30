// Variants ghost_rose and ghostRose both make the type GhostRose.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { variants: { ghost_rose: { a: ["x"] }, ghostRose: { b: ["y"] } } } }
fn main() {}
