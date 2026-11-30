use gpui_utils::gpui::prelude::*;
use gpui_utils::gpui::*;
use gpui_utils::tsx;

fn view() -> impl IntoElement {
    let el = tsx! { <div data-testid="x" class="flex" /> };
    el.w(px(3.))
}

fn main() {
    let _ = view;
}
