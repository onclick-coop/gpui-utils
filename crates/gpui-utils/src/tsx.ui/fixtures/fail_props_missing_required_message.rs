use gpui_utils::Props;

#[derive(Props)]
pub struct NeedProps {
    pub a: u32,
    pub b: u32,
    #[prop(default)]
    pub c: u32,
}

fn main() {
    let _ = NeedProps::builder().a(1).build();
}
