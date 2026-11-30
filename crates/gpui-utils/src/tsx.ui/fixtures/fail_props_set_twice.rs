use gpui_utils::Props;

#[derive(Props)]
pub struct OnceProps {
    pub a: u32,
}

fn main() {
    let _ = OnceProps::builder().a(1).a(2).build();
}
