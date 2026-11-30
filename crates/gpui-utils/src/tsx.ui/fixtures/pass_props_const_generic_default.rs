use gpui_utils::Props;

// A const parameter with a default: the default stays on the struct, out of the impls.
#[derive(Props)]
pub struct GridProps<const N: usize = 3> {
    pub cells: [u8; N],
}

fn main() {
    let _ = GridProps::<3>::builder().cells([0; 3]).build();
}
