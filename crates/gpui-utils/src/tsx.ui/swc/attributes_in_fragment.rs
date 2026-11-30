use gpui_utils::tsx;

// swc attributes-in-fragment: a fragment takes no attributes.
fn main() {
    let _ = tsx! { < key="nope"></> };
}
