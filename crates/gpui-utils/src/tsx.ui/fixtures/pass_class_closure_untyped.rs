use gpui_utils::tsx;

fn main() {
    let _ = tsx! { <div data-testid="x" class={|el| el} /> };
}
