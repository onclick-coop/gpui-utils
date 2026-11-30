// `tw_color!` takes a theme color, an opacity modifier, an arbitrary hex, or a `concat!` of
// literals, which a `macro_rules!` passes through, and works in a const.
use gpui_utils::tw::TwColor;
use gpui_utils::tw_color;

const RED: TwColor = tw_color!("red-500");

macro_rules! step {
    ($scale:literal, $step:literal) => {
        tw_color!(concat!($scale, "-", $step))
    };
}

fn main() {
    assert_eq!(step!("red", "500"), RED);
    assert_eq!(tw_color!("red-500/50").a, 0.5);
    assert_eq!(tw_color!("[#ff0000]").r, 1.0);
}
