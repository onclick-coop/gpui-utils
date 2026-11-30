use gpui_utils::tsx;

fn main() {
    // A string value is one argument; `gpui:id` is any builder method.
    let _ = tsx! { <div gpui:id="by-method" gpui:debug_selector={|| String::from("x")} /> };
}
