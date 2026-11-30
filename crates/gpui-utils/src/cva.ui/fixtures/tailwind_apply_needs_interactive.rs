// apply() needs an InteractiveElement, so a type that is only Styled is rejected.
use gpui_utils::cva::{Prop, cva};
use gpui::{Styled, StyleRefinement};
struct Plain(StyleRefinement);
impl Styled for Plain { fn style(&mut self) -> &mut StyleRefinement { &mut self.0 } }
cva! { #[tailwind] pub mod m { base: ["flex"] } }
fn main() { let _ = m::apply(Plain(Default::default()), &Default::default()); }
