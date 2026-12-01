//! `tw!` and `cva!` with the classes 0.2.0 adds, rendered in GPUI.

use gpui::{Context, IntoElement, Render, TestAppContext, Window, div, prelude::*};
use gpui_utils::cva::cva;
use gpui_utils::tw;

cva! {
    #[tailwind]
    mod card {
        base: ["aspect-video scrollbar-thin focus:outline-2"],
        variants: { size: { sm: ["aspect-square"], lg: ["aspect-[4/3]"] } },
    }
}

struct Card;

impl Render for Card {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        tw!(div().id("card"), "group aspect-[4/3] w-32 scrollbar-none overflow-hidden focus:opacity-50")
            .child(tw!(div().id("label").debug_selector(|| "label".into()), "group-hover:opacity-50 aspect-square w-4"))
            .child(card::apply(div().id("cva"), &card::Props::default()))
    }
}

#[gpui::test]
fn the_new_classes_render(cx: &mut TestAppContext) {
    let (_view, cx) = cx.add_window_view(|_, _| Card);
    cx.run_until_parked();
    let bounds = cx.debug_bounds("label").expect("the label renders");
    assert_eq!(bounds.size.width, bounds.size.height, "aspect-square keeps the label square");
}
