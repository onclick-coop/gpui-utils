use gpui_utils::tsx;

// swc wrong-closing-tag-fragment.
fn main() {
    let _ = tsx! { <p></> };
}
