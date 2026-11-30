use gpui_utils::tsx;

// swc wrong-opening-tag-fragment.
fn main() {
    let _ = tsx! { <></p> };
}
