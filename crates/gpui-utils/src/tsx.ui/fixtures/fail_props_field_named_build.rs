use gpui_utils::Props;

// A prop named `build` collides with the builder's `build()`.
#[derive(Props)]
pub struct ToolProps {
    pub build: u32,
}

fn main() {
    let _ = ToolProps::builder().build(1).build();
}
