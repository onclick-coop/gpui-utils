use gpui_utils::tsx;

fn main() {
    // The caller's `__out` inside a root fragment is shadowed by the macro's Vec.
    let __out: u32 = 3;
    let _: Vec<gpui_utils::gpui::AnyElement> = tsx! { <>{(__out + 1).to_string()}</> };
}
