// A compound condition on a key that isn't a variant; JS allows it and matches it
// against defaultVariants (cva returns "base g" here).
use gpui_utils::cva::{Prop, cva};
cva! { pub mod m { base: ["base"], variants: { s: { a: ["sa"] } }, default_variants: { ghost: x }, compound_variants: [{ conditions: { ghost: x }, class: ["g"] }] } }
fn main() {}
