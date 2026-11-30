use gpui_utils::tsx;

// swc basic 6: <日本語> is no element.
fn main() {
    let _ = tsx! { <日本語></日本語> };
}
