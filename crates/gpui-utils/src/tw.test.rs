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
        // The card sits inside a plain parent, since GPUI sizes a view's root element to the window.
        div().child(
            tw!(
                div().id("card").debug_selector(|| "card".into()),
                "group aspect-[4/3] w-32 scrollbar-none overflow-hidden focus:opacity-50"
            )
            .child(tw!(div().id("label").debug_selector(|| "label".into()), "group-hover:opacity-50 aspect-square w-4"))
            .child(card::apply(div().id("cva"), &card::Props::default())),
        )
    }
}

#[gpui::test]
fn the_new_classes_render(cx: &mut TestAppContext) {
    let (_view, cx) = cx.add_window_view(|_, _| Card);
    cx.run_until_parked();
    let bounds = cx.debug_bounds("label").expect("the label renders");
    assert_eq!(bounds.size.width, bounds.size.height, "aspect-square keeps the label square");
    let card = cx.debug_bounds("card").expect("the card renders");
    assert_eq!((f32::from(card.size.width), f32::from(card.size.height)), (128., 96.), "aspect-[4/3] at 128px wide is 96px tall");
}

struct Scrollers;

impl Render for Scrollers {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let area = |id: &'static str, class: &'static str| match class {
            "scrollbar-none" => tw!(div().id(id), "flex w-[100px] h-[40px] overflow-y-scroll scrollbar-none"),
            "scrollbar-thin" => tw!(div().id(id), "flex w-[100px] h-[40px] overflow-y-scroll scrollbar-thin"),
            _ => tw!(div().id(id), "flex w-[100px] h-[40px] overflow-y-scroll scrollbar-auto"),
        };
        let content = |id: &'static str| tw!(div().debug_selector(move || id.into()), "w-full h-[80px]");
        div()
            .child(area("none", "scrollbar-none").child(content("none-content")))
            .child(area("thin", "scrollbar-thin").child(content("thin-content")))
            .child(area("auto", "scrollbar-auto").child(content("auto-content")))
    }
}

/// GPUI paints no scrollbar; `scrollbar_width` only reserves layout space in a scroll
/// container, so each class narrows the content by its width.
#[gpui::test]
fn scrollbar_widths_reserve_layout_space(cx: &mut TestAppContext) {
    let (_view, cx) = cx.add_window_view(|_, _| Scrollers);
    cx.run_until_parked();
    for (id, width) in [("none-content", 100.), ("thin-content", 89.), ("auto-content", 85.)] {
        let bounds = cx.debug_bounds(id).unwrap_or_else(|| panic!("{id} renders"));
        assert_eq!(f32::from(bounds.size.width), width, "{id}");
    }
}
