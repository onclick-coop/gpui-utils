// base as a bare string, as cva("a b") takes it, isn't accepted.
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { base: "a b" } }
fn main() {}
