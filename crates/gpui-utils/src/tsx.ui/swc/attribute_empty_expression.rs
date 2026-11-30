use gpui_utils::tsx;

// swc attribute-empty-expression.
fn main() {
    let _ = tsx! { <div data-x={} /> };
}
