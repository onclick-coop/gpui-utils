use gpui_utils::tsx;

// A local `div` doesn't change what `<div>` means.
#[allow(dead_code)]
fn div() -> u32 {
    3
}

fn main() {
    let _: gpui_utils::gpui::Div = tsx! { <div class="flex" /> };
}
