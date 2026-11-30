use gpui_utils::tsx;

// swc wrong-closing-tag.
fn main() {
    let _ = tsx! { <p></div> };
}
