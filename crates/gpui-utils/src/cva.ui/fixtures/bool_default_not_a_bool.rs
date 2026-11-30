// A true/false variant's default that is neither.
use gpui_utils::cva::cva;
cva! { pub mod m { variants: { d: { true: ["t"], false: ["f"] } }, default_variants: { d: banana } } }
fn main() {}
