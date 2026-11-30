use gpui_utils::tsx;

fn main() {
    let x = 5u32;
    let y: u32 = tsx! { {x} };
    let _ = y;
}
