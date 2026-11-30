use gpui_utils::tsx;

#[allow(dead_code)]
fn foo() -> gpui_utils::gpui::Div {
    gpui_utils::gpui::div()
}

fn main() {
    // A same-named function doesn't make a lowercase tag valid.
    let _ = tsx! { <foo /> };
}
