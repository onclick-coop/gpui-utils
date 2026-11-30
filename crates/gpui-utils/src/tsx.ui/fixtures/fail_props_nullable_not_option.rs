// `#[prop(nullable)]` is for an `Option` field.
use gpui_utils::Props;

#[derive(Props)]
pub struct PickProps {
    #[prop(nullable)]
    pub value: u32,
}

fn main() {}
