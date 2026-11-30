use gpui_utils::tsx;

// swc adjacent-tags and JSX_invalid migrated_0001: adjacent roots.
fn main() {
    let _ = tsx! { <div>one</div><div>two</div> };
}
