use gpui_utils::tsx;

// swc nested-fragment-unclosed.
fn main() {
    let _ = tsx! { <><></> };
}
