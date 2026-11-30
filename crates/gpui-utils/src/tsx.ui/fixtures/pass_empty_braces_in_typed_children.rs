use gpui_utils::gpui::prelude::*;
use gpui_utils::gpui::{AnyElement, IntoElement, SharedString};
use gpui_utils::{Props, tsx};

#[derive(Props)]
pub struct GroupProps {
    #[prop(default)]
    pub children: Vec<AnyElement>,
}

#[allow(non_snake_case)]
pub fn Group(props: GroupProps) -> impl IntoElement {
    gpui_utils::gpui::div().children(props.children)
}

#[derive(Props)]
pub struct TitleProps {
    pub children: SharedString,
}

#[allow(non_snake_case)]
pub fn Title(props: TitleProps) -> impl IntoElement {
    props.children
}

#[derive(Props)]
pub struct PairProps {
    pub children: [AnyElement; 2],
}

#[allow(non_snake_case)]
pub fn Pair(props: PairProps) -> impl IntoElement {
    gpui_utils::gpui::div().children(props.children)
}

#[derive(Props)]
pub struct ListProps<T: 'static> {
    pub items: Vec<T>,
}

#[allow(non_snake_case)]
pub fn List<T: 'static>(props: ListProps<T>) -> impl IntoElement {
    let _ = props.items;
    gpui_utils::gpui::div()
}

pub mod ui {
    pub use super::{Group, GroupProps};
}

fn main() {
    // An empty `{}` or `{/* comment */}` child is no child, but it still turns the children into
    // a Vec, so a SharedString or array children prop no longer fits.
    let _ = tsx! { <Title>{/* note */}Hello</Title> };
}
