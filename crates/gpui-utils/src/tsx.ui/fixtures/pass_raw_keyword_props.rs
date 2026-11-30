use gpui_utils::{Props, tsx};

#[derive(Props)]
pub struct KwProps {
    #[prop(default)]
    pub r#type: u32,
    #[prop(default)]
    pub r#for: u32,
    #[prop(default)]
    pub r#match: u32,
}

#[allow(non_snake_case)]
pub fn Kw(p: KwProps) -> u32 {
    p.r#type + p.r#for + p.r#match
}

fn main() {
    assert_eq!(tsx! { <Kw type={1} for={2} match={3} /> }, 6);
    let base = KwProps::builder().r#type(1).build();
    assert_eq!(tsx! { <Kw {..base} for={5} /> }, 6);
}
