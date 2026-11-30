use gpui::{IntoElement, SharedString};
use gpui_utils::{Props, tsx};

#[derive(Props)]
pub struct BadgeProps {
    #[prop(into)]
    pub label: SharedString,
    #[prop(default)]
    pub active: bool,
}

#[allow(non_snake_case)]
pub fn Badge(props: BadgeProps) -> impl IntoElement {
    let _ = (props.label, props.active);
    gpui::div()
}

fn main() {
    let props = BadgeProps::builder().label("x").build();
    let _ = tsx! { <Badge active {..props} /> };
}
