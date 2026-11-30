// `tw_color!` resolves a theme color at compile time, so an unknown one fails to compile.
use gpui_utils::tw_color;

fn main() {
    let _ = tw_color!("lavendar-300");
}
