// A true/false variant's compound condition that is neither.
use gpui_utils::cva::cva;
cva! { pub mod m { variants: { d: { true: ["t"], false: ["f"] } }, compound_variants: [{ conditions: { d: banana }, class: ["cv"] }] } }
fn main() {}
