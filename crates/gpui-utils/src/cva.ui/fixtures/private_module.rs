// A private config isn't reachable from another module.
use gpui_utils::cva::{Prop, cva};
mod inner { use gpui_utils::cva::cva; cva! { mod hidden { base: ["h"] } } }
fn main() { let _ = inner::hidden::classes(&Default::default()); }
