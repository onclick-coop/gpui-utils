// A variant value cva! doesn't declare fails to compile, as TypeScript's VariantProps rejects it.
use gpui_utils::cva::{Prop, cva};

cva! {
    pub mod button {
        base: ["button"],
        variants: { intent: { primary: ["button--primary"] } },
    }
}

fn main() {
    let _ = button::Props { intent: Prop::Is(button::Intent::Bogus), ..Default::default() };
}
