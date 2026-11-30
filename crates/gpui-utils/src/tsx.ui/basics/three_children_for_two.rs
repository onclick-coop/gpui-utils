use gpui::{AnyElement, IntoElement};
use gpui_utils::{Props, tsx};

#[derive(Props)]
pub struct OneProps {
    pub children: AnyElement,
}
#[allow(non_snake_case)]
pub fn One(props: OneProps) -> impl IntoElement {
    let _ = props.children;
    gpui::div()
}

#[derive(Props)]
pub struct PairProps {
    pub children: [AnyElement; 2],
}
#[allow(non_snake_case)]
pub fn Pair(props: PairProps) -> impl IntoElement {
    let _ = props.children;
    gpui::div()
}

#[derive(Props)]
pub struct EmptyProps {}
#[allow(non_snake_case)]
pub fn Empty(_props: EmptyProps) -> impl IntoElement {
    gpui::div()
}

fn main() {
    let _ = tsx! { <Pair><div /><div /><div /></Pair> };
}
