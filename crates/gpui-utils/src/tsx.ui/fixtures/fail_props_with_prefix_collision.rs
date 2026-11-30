use gpui_utils::Props;

// Props `x` and `with_x` both generate a `with_x` method.
#[derive(Props)]
pub struct PairProps {
    #[prop(default)]
    pub x: u32,
    #[prop(default)]
    pub with_x: u32,
}

fn main() {
    let _ = PairProps::builder().x(1).with_x(2).build();
}
