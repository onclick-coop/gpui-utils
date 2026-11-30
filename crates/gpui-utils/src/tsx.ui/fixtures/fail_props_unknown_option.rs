use gpui_utils::Props;

#[derive(Props)]
pub struct BadProps {
    #[prop(skip)]
    pub a: u32,
}

fn main() {}
