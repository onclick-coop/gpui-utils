use gpui_utils::tsx;

// swc issue-10586, 6977: a spread is an attribute of its own.
fn main() {
    let _ = tsx! { <div data-x={...b} /> };
}
