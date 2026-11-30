use gpui_utils::tsx;

// Bug: a second `data-testid` compiles and is silently ignored for the first one's value.
fn main() {
    let _ = tsx! { <div data-testid="first" data-testid="second" /> };
}
