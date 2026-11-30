use gpui_utils::Props;

// A prop named `__state` collides with the builder's marker field.
#[derive(Props)]
pub struct StateProps {
    pub __state: u32,
}

fn main() {
    let _ = StateProps::builder().__state(1).build();
}
