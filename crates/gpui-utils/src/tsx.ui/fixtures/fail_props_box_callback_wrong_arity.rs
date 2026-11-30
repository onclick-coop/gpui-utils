use gpui_utils::Props;

#[derive(Props)]
pub struct CbProps {
    pub on_change: Box<dyn Fn(u32)>,
}

fn main() {
    let _ = CbProps::builder().on_change(|a: u32, b: u32| { let _ = (a, b); }).build();
}
