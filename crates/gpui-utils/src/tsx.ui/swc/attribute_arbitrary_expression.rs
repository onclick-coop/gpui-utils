use gpui_utils::tsx;

// swc attribute-arbitrary-expression: a value is a string or {expr}.
fn main() {
    let _ = tsx! { <div data-x=bar() /> };
}
