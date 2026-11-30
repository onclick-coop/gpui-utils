// `#[prop(nullable)]`: the setter takes the `Option` itself, so `None` can be passed, as Vue's
// `default: null`; left out, it's `None`.
use gpui_utils::gpui::{IntoElement, SharedString};
use gpui_utils::{Props, tsx};

#[derive(Props)]
pub struct PickProps {
    #[prop(nullable, into)]
    pub value: Option<SharedString>,
    #[prop(nullable)]
    pub count: Option<u32>,
}

#[allow(non_snake_case)]
pub fn Pick(props: PickProps) -> impl IntoElement {
    let _ = (props.value, props.count);
    gpui_utils::gpui::div()
}

fn main() {
    let chosen: Option<&str> = None;
    let _ = tsx! { <Pick value={chosen} count={Some(2)} /> };
    let _ = tsx! { <Pick value={Some("a")} /> };
    let _ = tsx! { <Pick /> };
}
