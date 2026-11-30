//! Stress fixtures for `tsx!` and `#[derive(Props)]`: runtime renders in GPUI's test harness,
//! text checks through components that capture their text children, and trybuild
//! compile-pass and compile-fail cases in `src/tsx.ui/fixtures/`.
//!
//! A fixture that shows a bug is `
#![allow(non_snake_case, non_camel_case_types, clippy::let_unit_value)]

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, Bounds, Context, IntoElement, Modifiers, Pixels, Render, SharedString, TestAppContext, VisualTestContext, Window,
    prelude::*, px,
};
use gpui_utils::{Props, props::FromChildren, tsx};

// --- Harness ---

struct Fixture(Box<dyn Fn() -> AnyElement>);

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // Content-sized, so the root doesn't stretch to the window.
        gpui::div().flex().flex_col().items_start().child((self.0)())
    }
}

fn mount(cx: &mut TestAppContext, view: impl Fn() -> AnyElement + 'static) -> &mut VisualTestContext {
    let (_, cx) = cx.add_window_view(|_, _| Fixture(Box::new(view)));
    cx.run_until_parked();
    cx
}

fn at(cx: &mut VisualTestContext, id: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(id).unwrap_or_else(|| panic!("{id} not rendered"))
}

fn size(cx: &mut VisualTestContext, id: &'static str) -> (f32, f32) {
    let b = at(cx, id);
    (f32::from(b.size.width), f32::from(b.size.height))
}

// --- Text capture: components whose children are strings, so text can be asserted ---

#[derive(Props)]
pub struct CapProps {
    pub children: SharedString,
}

/// One text child, as a `String`.
pub fn Cap(props: CapProps) -> String {
    props.children.to_string()
}

/// Every child as a string, in order.
#[derive(Default)]
pub struct Parts(pub Vec<String>);

macro_rules! parts {
    ($($n:ident),*) => {
        impl<$($n: ToString),*> FromChildren<($($n,)*)> for Parts {
            #[allow(unused_variables)]
            fn from_children(($($n,)*): ($($n,)*)) -> Self {
                Parts(vec![$($n.to_string()),*])
            }
        }
    };
}
parts!();
parts!(A);
parts!(A, B);
parts!(A, B, C);
parts!(A, B, C, D);
parts!(A, B, C, D, E);

#[derive(Props)]
pub struct SeeProps {
    #[prop(default)]
    pub children: Parts,
}

pub fn See(props: SeeProps) -> Vec<String> {
    props.children.0
}

// --- Text ---

#[test]
fn text_single_line() {
    assert_eq!(tsx! { <Cap>Hello world</Cap> }, "Hello world");
}

#[test]
fn text_single_line_keeps_inner_spacing() {
    assert_eq!(tsx! { <Cap>two   spaced    words</Cap> }, "two   spaced    words");
}

#[test]
fn text_single_line_keeps_outer_spacing() {
    assert_eq!(tsx! { <Cap>  padded  </Cap> }, "  padded  ");
}

#[test]
fn text_multi_line_joins_trimmed_lines() {
    let text = tsx! {
        <Cap>
            Hello
                world

            again
        </Cap>
    };
    assert_eq!(text, "Hello world again");
}

#[test]
fn text_whitespace_only_multi_line_is_no_child() {
    let parts = tsx! {
        <See>
        </See>
    };
    assert!(parts.is_empty());
}

#[test]
fn text_whitespace_only_single_line_is_a_space() {
    assert_eq!(tsx! { <See> </See> }, vec![" ".to_string()]);
}

#[test]
fn text_next_to_an_expression_keeps_its_space() {
    let name = "Ada";
    assert_eq!(tsx! { <See>Hello {name}!</See> }, vec!["Hello ", "Ada", "!"]);
}

#[test]
fn text_space_between_expressions() {
    let (a, b) = ("a", "b");
    assert_eq!(tsx! { <See>{a} {b}</See> }, vec!["a", " ", "b"]);
}

#[test]
fn text_entities_named() {
    let text = tsx! { <Cap>&amp;&lt;&gt;&quot;&apos;&nbsp;&copy;&reg;&trade;&hellip;&mdash;&ndash;&lsquo;&rsquo;&ldquo;&rdquo;&bull;&middot;&times;&divide;&larr;&rarr;&uarr;&darr;</Cap> };
    assert_eq!(text, "&<>\"'\u{a0}©®™…—–‘’“”•·×÷←→↑↓");
}

#[test]
fn text_entities_numeric() {
    assert_eq!(tsx! { <Cap>&#65;&#x41;&#x6a;&#128512;&#xD83D;&#xDE00;&#00065;</Cap> }, "AAj😀😀A");
}

#[test]
fn text_entities_malformed_stay() {
    assert_eq!(tsx! { <Cap>&foo; &#; &#x; & alone &amp</Cap> }, "&foo; &#; &#x; & alone &amp");
}

#[test]
fn text_entities_in_quoted_text_decode_too() {
    assert_eq!(tsx! { <Cap>"&amp; <b>"</Cap> }, "& <b>");
}

#[test]
fn text_rust_like_tokens() {
    let text = tsx! { <Cap>a -> b => c @ d = 42 + 2.5 :: e, f; g! h? j$ k% l^ m* n~ o| p..q</Cap> };
    assert_eq!(text, "a -> b => c @ d = 42 + 2.5 :: e, f; g! h? j$ k% l^ m* n~ o| p..q");
}

#[test]
fn text_numbers_and_suffixes() {
    assert_eq!(tsx! { <Cap>1st 2nd 3.14 0xFF 1_000 1e3 10px</Cap> }, "1st 2nd 3.14 0xFF 1_000 1e3 10px");
}

#[test]
fn text_brackets_and_apostrophes() {
    assert_eq!(tsx! { <Cap>(a) [b] rock 'n' roll</Cap> }, "(a) [b] rock 'n' roll");
}

#[test]
fn text_quoted_keeps_what_rust_cant_lex() {
    assert_eq!(tsx! { <Cap>"don't: <b> {} // \\ 😀 “quoted”"</Cap> }, "don't: <b> {} // \\ 😀 “quoted”");
}

#[test]
fn text_quoted_and_bare_mix() {
    assert_eq!(tsx! { <Cap>Say "hi" twice</Cap> }, "Say hi twice");
}

/// A `\n` escape inside quoted text is a line break, so JSX's line joining collapses it.
#[test]
fn text_quoted_newline_escape_collapses() {
    assert_eq!(tsx! { <Cap>"a\nb"</Cap> }, "a b");
}

/// A `//` in bare text starts a Rust comment, which eats the rest of the line.
#[test]
fn text_double_slash_is_a_comment() {
    let text = tsx! {
        <Cap>
            see http://example.com
        </Cap>
    };
    assert_eq!(text, "see http:");
}

#[test]
fn text_unicode_identifiers() {
    assert_eq!(tsx! { <Cap>héllo 中文 naïve Ωmega</Cap> }, "héllo 中文 naïve Ωmega");
}

#[test]
fn text_rust_keywords() {
    assert_eq!(tsx! { <Cap>fn let match self Self crate true</Cap> }, "fn let match self Self crate true");
}

#[test]
fn text_and_expressions_in_order() {
    let n = 3;
    let parts = tsx! {
        <See>
            first
            {n}
            "second one"
            {"lit"}
        </See>
    };
    assert_eq!(parts, vec!["first", "3", "second one", "lit"]);
}

#[test]
fn text_empty_braces_are_no_child_in_an_element() {
    let _ = tsx! { <div>{}{/* nothing */}</div> };
}

// --- Elements ---

#[gpui::test]
fn every_html_tag_renders(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        tsx! {
            <div data-testid="root">
                <div data-testid="div" /><span data-testid="span" /><p data-testid="p" />
                <h1 data-testid="h1" /><h2 data-testid="h2" /><h3 data-testid="h3" />
                <h4 data-testid="h4" /><h5 data-testid="h5" /><h6 data-testid="h6" />
                <section data-testid="section" /><header data-testid="header" /><footer data-testid="footer" />
                <nav data-testid="nav" /><main data-testid="main" /><aside data-testid="aside" />
                <article data-testid="article" /><ul data-testid="ul" /><ol data-testid="ol" />
                <li data-testid="li" /><label data-testid="label" /><button data-testid="button" />
                <a data-testid="a" /><strong data-testid="strong" /><em data-testid="em" />
                <small data-testid="small" /><pre data-testid="pre" /><code data-testid="code" />
                <form data-testid="form" /><fieldset data-testid="fieldset" /><legend data-testid="legend" />
                <figure data-testid="figure" /><figcaption data-testid="figcaption" /><blockquote data-testid="blockquote" />
                <dl data-testid="dl" /><dt data-testid="dt" /><dd data-testid="dd" />
                <table data-testid="table" /><thead data-testid="thead" /><tbody data-testid="tbody" />
                <tr data-testid="tr" /><td data-testid="td" /><th data-testid="th" />
            </div>
        }
        .into_any_element()
    });
    for tag in [
        "div",
        "span",
        "p",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "section",
        "header",
        "footer",
        "nav",
        "main",
        "aside",
        "article",
        "ul",
        "ol",
        "li",
        "label",
        "button",
        "a",
        "strong",
        "em",
        "small",
        "pre",
        "code",
        "form",
        "fieldset",
        "legend",
        "figure",
        "figcaption",
        "blockquote",
        "dl",
        "dt",
        "dd",
        "table",
        "thead",
        "tbody",
        "tr",
        "td",
        "th",
    ] {
        at(cx, tag);
    }
}

#[gpui::test]
fn svg_with_a_path(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        tsx! {
            <div data-testid="root">
                <svg path="icons/check.svg" class="w-4 h-4" />
            </div>
        }
        .into_any_element()
    });
    at(cx, "root");
}

#[gpui::test]
fn id_and_test_id(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        tsx! {
            <div id="root" class="flex flex-col">
                <div id="own-id" data-testid="selector" class="h-4 w-4" />
                <div data-testid="auto-id" class="h-4 w-4" />
            </div>
        }
        .into_any_element()
    });
    at(cx, "selector");
    at(cx, "auto-id");
}

#[gpui::test]
fn test_id_is_evaluated_once(cx: &mut TestAppContext) {
    let (calls, renders) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let (counted, rendered) = (calls.clone(), renders.clone());
    let cx = mount(cx, move || {
        rendered.set(rendered.get() + 1);
        let counted = counted.clone();
        let next = move || {
            counted.set(counted.get() + 1);
            SharedString::from("once")
        };
        tsx! { <div data-testid={next()} role="group" aria-label="x" class="h-4 w-4" /> }.into_any_element()
    });
    at(cx, "once");
    assert!(renders.get() >= 1);
    assert_eq!(calls.get(), renders.get(), "one evaluation per render, though the id is used three times");
}

#[gpui::test]
fn class_repeated_utility(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        tsx! {
            <div data-testid="root">
                <div data-testid="a" class="w-4 h-5 h-4" />
                <div data-testid="b" class="w-4 h-4 h-5" />
            </div>
        }
        .into_any_element()
    });
    assert_eq!((size(cx, "a").1, size(cx, "b").1), (16., 20.));
}

#[gpui::test]
fn class_string(cx: &mut TestAppContext) {
    let cx = mount(cx, || tsx! { <div data-testid="x" class="w-8 h-4" /> }.into_any_element());
    assert_eq!(size(cx, "x"), (32., 16.));
}

#[gpui::test]
fn several_class_attributes_join(cx: &mut TestAppContext) {
    let cx = mount(cx, || tsx! { <div data-testid="x" class="w-8" class="h-4" class="" /> }.into_any_element());
    assert_eq!(size(cx, "x"), (32., 16.));
}

#[gpui::test]
fn class_applier(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        let wide = |el: gpui::Stateful<gpui::Div>| el.w(px(40.)).h(px(10.));
        tsx! { <div data-testid="x" class={wide} /> }.into_any_element()
    });
    assert_eq!(size(cx, "x"), (40., 10.));
}

#[gpui::test]
fn class_applier_on_a_plain_div(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        tsx! {
            <div data-testid="root" class="flex">
                <div class={|el: gpui::Div| el.w(px(40.)).h(px(10.))} />
            </div>
        }
        .into_any_element()
    });
    assert_eq!(size(cx, "root").0, 40.);
}

#[gpui::test]
fn class_applier_and_string_both_apply(cx: &mut TestAppContext) {
    let cx =
        mount(cx, || tsx! { <div data-testid="x" class="h-4" class={|el: gpui::Stateful<gpui::Div>| el.w(px(40.))} /> }.into_any_element());
    assert_eq!(size(cx, "x"), (40., 16.));
}

#[gpui::test]
fn class_order_is_source_order(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        tsx! { <div data-testid="x" class="w-8 h-4" class={|el: gpui::Stateful<gpui::Div>| el.w(px(40.))} /> }.into_any_element()
    });
    assert_eq!(size(cx, "x").0, 40.);
}

#[gpui::test]
fn very_long_class_string(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        tsx! {
            <div data-testid="x" class="flex flex-col items-center justify-center gap-1 gap-2 gap-3 gap-4 p-1 p-2 p-3 p-4 px-1 px-2 py-1 py-2 m-0 m-1 rounded bg-red-500 bg-zinc-100 text-sm text-zinc-100 text-red-500 overflow-hidden w-1 w-2 w-3 w-4 w-5 w-6 w-7 w-8 w-9 w-10 w-11 w-12 w-16 w-20 w-24 h-1 h-2 h-3 h-4 h-5 h-6 h-7 h-8 h-9 h-10 h-12 h-16 h-20 w-8 h-4" />
        }
        .into_any_element()
    });
    assert_eq!(size(cx, "x"), (32., 16.), "the last width and height win");
}

#[gpui::test]
fn role_and_aria_attributes(cx: &mut TestAppContext) {
    let checked = true;
    let cx = mount(cx, move || {
        tsx! {
            <div data-testid="root" class="flex flex-col">
                <div data-testid="button" role="button" aria-label="Press" class="h-4" />
                <div data-testid="tabs" role="tab-list" aria-label={SharedString::from("Tabs")} class="h-4" />
                <div data-testid="switch" role={gpui::Role::Switch} aria-checked={checked} class="h-4" />
                <div data-testid="toggle" role="button" aria-pressed={!checked} class="h-4" />
                <div data-testid="flag" role="check-box" aria-checked class="h-4" />
                <div data-testid="heading" role="heading" aria-level={2} class="h-4">Title</div>
                <div data-testid="tab" role="tab" aria-selected={true} aria-expanded={false} class="h-4" />
                <div id="plain-id" role="group" aria-label="by id" class="h-4" />
            </div>
        }
        .into_any_element()
    });
    for id in ["button", "tabs", "switch", "toggle", "flag", "heading", "tab"] {
        at(cx, id);
    }
}

#[gpui::test]
fn data_attributes_are_dropped(cx: &mut TestAppContext) {
    let cx = mount(cx, || tsx! { <div data-testid="x" data-state="open" data-index={3} data-flag class="h-4 w-4" /> }.into_any_element());
    assert_eq!(size(cx, "x"), (16., 16.));
}

#[gpui::test]
fn on_click_runs_the_handler(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let counted = clicks.clone();
    let cx = mount(cx, move || {
        let counted = counted.clone();
        tsx! { <button data-testid="b" class="w-8 h-8" onClick={move |_, _, _| counted.set(counted.get() + 1)} /> }.into_any_element()
    });
    let center = at(cx, "b").center();
    cx.simulate_click(center, Modifiers::none());
    cx.simulate_click(center, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(clicks.get(), 2);
}

#[gpui::test]
fn gpui_methods(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        tsx! {
            <div data-testid="root" gpui:flex gpui:flex_col>
                <div data-testid="one" gpui:w={px(24.)} gpui:h={px(8.)} />
                <div data-testid="two" gpui:when={true, |el| el.w(px(12.)).h(px(6.))} />
                <div data-testid="three" gpui:when={false, |el| el.w(px(99.))} gpui:size={px(5.)} />
            </div>
        }
        .into_any_element()
    });
    assert_eq!(size(cx, "one"), (24., 8.));
    assert_eq!(size(cx, "two"), (12., 6.));
    assert_eq!(size(cx, "three"), (5., 5.));
}

#[gpui::test]
fn unicode_attributes(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        tsx! { <div data-testid="ünïcødé-😀" role="note" aria-label="héllo “world” 中文" class="h-4 w-4" /> }.into_any_element()
    });
    at(cx, "ünïcødé-😀");
}

#[gpui::test]
fn raw_string_attributes(cx: &mut TestAppContext) {
    let cx = mount(cx, || tsx! { <div data-testid=r#"raw"# class=r"h-4 w-4" /> }.into_any_element());
    assert_eq!(size(cx, "raw"), (16., 16.));
}

// --- Children ---

#[gpui::test]
fn expression_spread_and_nested_children(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        let rows = (0..3).map(|i| tsx! { <div data-testid={format!("row-{i}")} class="h-4 w-4" /> });
        let single = tsx! { <div data-testid="single" class="h-4 w-4" /> };
        tsx! {
            <div data-testid="root" class="flex flex-col">
                {single}
                {}
                {..rows}
                <div data-testid="nested"><div data-testid="inner" class="h-4 w-4" /></div>
                {..Vec::<AnyElement>::new()}
            </div>
        }
        .into_any_element()
    });
    let (r0, r2) = (at(cx, "row-0"), at(cx, "row-2"));
    assert_eq!(f32::from(r2.origin.y - r0.origin.y), 32.);
    assert_eq!(f32::from(r0.origin.y - at(cx, "single").origin.y), 16.);
    at(cx, "inner");
}

#[gpui::test]
fn fragments_root_nested_and_in_components(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        let root: Vec<AnyElement> = tsx! {
            <>
                <div data-testid="a" class="h-4 w-4" />
                text
                <div data-testid="b" class="h-4 w-4" />
            </>
        };
        tsx! {
            <div data-testid="root" class="flex flex-col">
                {..root}
                <Group>
                    <>
                        <div data-testid="c" class="h-4 w-4" />
                        <div data-testid="d" class="h-4 w-4" />
                    </>
                </Group>
            </div>
        }
        .into_any_element()
    });
    for id in ["a", "b", "c", "d"] {
        at(cx, id);
    }
    assert_eq!(f32::from(at(cx, "d").origin.y - at(cx, "c").origin.y), 16.);
}

#[test]
fn empty_root_fragment_and_braces() {
    let a: Vec<AnyElement> = tsx! { <></> };
    let b: Vec<AnyElement> = tsx! { {} };
    assert!(a.is_empty() && b.is_empty());
}

#[gpui::test]
fn deep_nesting(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        tsx! {
            <div data-testid="d0" class="p-1"><div class="p-1"><div class="p-1"><div class="p-1"><div class="p-1">
            <div class="p-1"><div class="p-1"><div class="p-1"><div class="p-1"><div class="p-1">
            <div class="p-1"><div class="p-1"><div class="p-1"><div class="p-1"><div class="p-1">
            <div class="p-1"><div class="p-1"><div class="p-1"><div class="p-1"><div class="p-1">
            <div class="p-1"><div class="p-1"><div class="p-1"><div class="p-1"><div class="p-1">
            <div class="p-1"><div class="p-1"><div class="p-1"><div class="p-1"><div class="p-1">
                <div data-testid="leaf" class="h-4 w-4" />
            </div></div></div></div></div>
            </div></div></div></div></div>
            </div></div></div></div></div>
            </div></div></div></div></div>
            </div></div></div></div></div>
            </div></div></div></div></div>
        }
        .into_any_element()
    });
    let (outer, leaf) = (at(cx, "d0"), at(cx, "leaf"));
    assert_eq!(f32::from(leaf.origin.x - outer.origin.x), 30. * 4., "30 levels of p-1");
}

#[gpui::test]
fn many_children(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        tsx! {
            <div data-testid="root" class="flex flex-col">
                <div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/>
                <div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/>
                <div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/>
                <div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/>
                <div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/>
            </div>
        }
        .into_any_element()
    });
    assert_eq!(size(cx, "root").1, 50. * 4.);
}

// --- Components ---

#[derive(Props)]
pub struct GroupProps {
    #[prop(default)]
    pub children: Vec<AnyElement>,
}

pub fn Group(props: GroupProps) -> impl IntoElement {
    tsx! { <div class="flex flex-col">{..props.children}</div> }
}

pub mod ui {
    use super::*;

    pub mod inner {
        use super::*;

        #[derive(Props)]
        pub struct DeepProps {
            #[prop(into)]
            pub id: SharedString,
        }

        pub fn Deep(props: DeepProps) -> impl IntoElement {
            tsx! { <div data-testid={props.id} class="h-4 w-4" /> }
        }
    }

    /// A lowercase component reached by a path, named like an element.
    #[derive(Props)]
    pub struct divProps {
        #[prop(into)]
        pub id: SharedString,
    }

    #[allow(non_camel_case_types)]
    pub fn div(props: divProps) -> impl IntoElement {
        tsx! { <span data-testid={props.id} class="h-4 w-8" /> }
    }
}

/// Every kind of field.
#[derive(Props)]
pub struct KitchenSinkProps {
    pub required: u32,
    #[prop(into)]
    pub label: SharedString,
    #[prop(default)]
    pub flag: bool,
    #[prop(default = 7)]
    pub seven: u32,
    pub maybe: Option<u32>,
    #[prop(into)]
    pub maybe_label: Option<SharedString>,
    pub r#type: &'static str,
    #[prop(default)]
    pub is_open: bool,
    #[prop(default)]
    pub aria_label: &'static str,
    pub on_boxed: Box<dyn Fn(u32) -> u32>,
    pub on_rc: std::rc::Rc<dyn Fn(&str) -> usize>,
    pub on_maybe: Option<Box<dyn Fn() -> u32>>,
    pub on_maybe_rc: Option<std::rc::Rc<dyn Fn() -> u32>>,
}

#[derive(Debug, PartialEq)]
pub struct Kitchen {
    pub required: u32,
    pub label: String,
    pub flag: bool,
    pub seven: u32,
    pub maybe: Option<u32>,
    pub maybe_label: Option<String>,
    pub r#type: &'static str,
    pub is_open: bool,
    pub aria_label: &'static str,
    pub boxed: u32,
    pub rc: usize,
    pub maybe_fn: Option<u32>,
    pub maybe_rc: Option<u32>,
}

pub fn KitchenSink(p: KitchenSinkProps) -> Kitchen {
    Kitchen {
        required: p.required,
        label: p.label.to_string(),
        flag: p.flag,
        seven: p.seven,
        maybe: p.maybe,
        maybe_label: p.maybe_label.map(|l| l.to_string()),
        r#type: p.r#type,
        is_open: p.is_open,
        aria_label: p.aria_label,
        boxed: (p.on_boxed)(1),
        rc: (p.on_rc)("four"),
        maybe_fn: p.on_maybe.map(|f| f()),
        maybe_rc: p.on_maybe_rc.map(|f| f()),
    }
}

#[test]
fn props_defaults_fill_in() {
    let k = tsx! { <KitchenSink required={1} label="l" type="t" onBoxed={|x| x + 1} onRc={|s| s.len()} /> };
    assert_eq!(
        k,
        Kitchen {
            required: 1,
            label: "l".into(),
            flag: false,
            seven: 7,
            maybe: None,
            maybe_label: None,
            r#type: "t",
            is_open: false,
            aria_label: "",
            boxed: 2,
            rc: 4,
            maybe_fn: None,
            maybe_rc: None,
        }
    );
}

#[test]
fn props_every_field_set() {
    let k = tsx! {
        <KitchenSink
            required={1}
            label={String::from("owned")}
            flag
            seven={8}
            maybe={9}
            maybeLabel="ml"
            type="t"
            is-open
            aria-label="kebab"
            on_boxed={|x| x * 10}
            onRc={|s| s.len() * 2}
            onMaybe={|| 5}
            onMaybeRc={|| 6}
        />
    };
    assert_eq!(
        (
            k.label.as_str(),
            k.flag,
            k.seven,
            k.maybe,
            k.maybe_label.as_deref(),
            k.is_open,
            k.aria_label,
            k.boxed,
            k.rc,
            k.maybe_fn,
            k.maybe_rc
        ),
        ("owned", true, 8, Some(9), Some("ml"), true, "kebab", 10, 8, Some(5), Some(6))
    );
}

#[test]
fn props_attribute_name_spellings() {
    let a = tsx! { <KitchenSink required={1} label="l" type="t" isOpen ariaLabel="camel" onBoxed={|x| x} onRc={|s| s.len()} /> };
    let b = tsx! { <KitchenSink required={1} label="l" type="t" is_open aria_label="snake" on-boxed={|x| x} on-rc={|s| s.len()} /> };
    assert_eq!((a.is_open, a.aria_label, b.is_open, b.aria_label), (true, "camel", true, "snake"));
}

#[test]
fn spread_first_then_overrides() {
    let base = || KitchenSinkProps::builder().required(1).label("base").r#type("t").on_boxed(|x| x).on_rc(|s| s.len()).flag(true).build();
    let plain = tsx! { <KitchenSink {..base()} /> };
    assert_eq!((plain.label.as_str(), plain.flag), ("base", true));
    let over = tsx! { <KitchenSink {..base()} required={2} label="over" flag={false} type="u" seven={1} /> };
    assert_eq!((over.required, over.label.as_str(), over.flag, over.r#type, over.seven), (2, "over", false, "u", 1));
}

#[test]
fn spread_allows_the_same_prop_twice() {
    // Without a spread, a prop written twice is a compile error; after one, `with_*` takes it again.
    let base = KitchenSinkProps::builder().required(1).label("b").r#type("t").on_boxed(|x| x).on_rc(|s| s.len()).build();
    let k = tsx! { <KitchenSink {..base} seven={1} seven={2} /> };
    assert_eq!(k.seven, 2);
}

#[gpui::test]
fn path_tags_and_same_named_components(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        tsx! {
            <div data-testid="root" class="flex">
                <ui::inner::Deep id="deep" />
                <ui::div id="lower" />
                <div data-testid="real" class="h-4 w-4" />
            </div>
        }
        .into_any_element()
    });
    at(cx, "deep");
    assert_eq!(size(cx, "lower"), (32., 16.));
    assert_eq!(size(cx, "real"), (16., 16.));
}

#[derive(Props)]
pub struct ListProps<T: ToString + 'static> {
    pub items: Vec<T>,
    #[prop(default)]
    pub prefix: &'static str,
}

pub fn List<T: ToString + 'static>(props: ListProps<T>) -> Vec<String> {
    props.items.iter().map(|i| format!("{}{}", props.prefix, i.to_string())).collect()
}

#[test]
fn generic_props_inferred_and_turbofish() {
    assert_eq!(tsx! { <List items={vec![1, 2]} /> }, vec!["1", "2"]);
    assert_eq!(tsx! { <List::<u8> items={vec![3]} prefix="#" /> }, vec!["#3"]);
    let base = ListProps::<&str>::builder().items(vec!["a"]).build();
    assert_eq!(tsx! { <List::<&str> {..base} prefix=">" /> }, vec![">a"]);
}

#[derive(Props)]
pub struct LabelProps<'a> {
    pub text: &'a str,
    #[prop(default)]
    pub suffix: &'a str,
}

pub fn Label<'a>(props: LabelProps<'a>) -> String {
    format!("{}{}", props.text, props.suffix)
}

#[test]
fn lifetimes_in_props() {
    let owned = String::from("borrowed");
    let suffix = String::from("!");
    assert_eq!(tsx! { <Label text={&owned} suffix={&suffix} /> }, "borrowed!");
}

#[derive(Props)]
pub struct WhereCompProps<T>
where
    T: Clone + Default,
{
    #[prop(default)]
    pub value: T,
}

pub fn WhereComp<T: Clone + Default>(props: WhereCompProps<T>) -> T {
    props.value
}

#[test]
fn where_clause_and_all_defaults() {
    assert_eq!(tsx! { <WhereComp::<u32> /> }, 0);
    assert_eq!(tsx! { <WhereComp value={5u32} /> }, 5);
}

#[derive(Props)]
pub struct NothingProps {}

pub fn Nothing(_: NothingProps) -> impl IntoElement {
    gpui::Empty
}

#[test]
fn props_with_no_fields() {
    let _ = tsx! { <Nothing /> };
}

// FromChildren shapes.

#[derive(Props)]
pub struct OneProps {
    pub children: AnyElement,
}
pub fn One(p: OneProps) -> impl IntoElement {
    tsx! { <div data-testid="one" class="flex">{p.children}</div> }
}

#[derive(Props)]
pub struct MaybeProps {
    pub children: Option<AnyElement>,
}
pub fn Maybe(p: MaybeProps) -> impl IntoElement {
    let id = if p.children.is_some() { "maybe-some" } else { "maybe-none" };
    tsx! { <div data-testid={id} class="flex h-4 w-4">{..p.children}</div> }
}

#[derive(Props)]
pub struct ArrProps<const N: usize> {
    pub children: [AnyElement; N],
}
pub fn Arr<const N: usize>(p: ArrProps<N>) -> impl IntoElement {
    let id = SharedString::from(format!("arr-{N}"));
    tsx! { <div data-testid={id} class="flex">{..p.children}</div> }
}

#[derive(Props)]
pub struct RenderPropProps {
    pub children: Box<dyn Fn(&u32) -> AnyElement>,
}
pub fn RenderProp(p: RenderPropProps) -> impl IntoElement {
    tsx! { <div class="flex">{(p.children)(&7)}</div> }
}

#[gpui::test]
fn every_children_shape(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        tsx! {
            <div data-testid="root" class="flex flex-col items-start">
                <Group />
                <Group><div data-testid="g1" class="h-4 w-4" />text{"expr"}</Group>
                <One><div data-testid="only" class="h-4 w-4" /></One>
                <Maybe />
                <div><Maybe><div data-testid="inside-maybe" class="h-4 w-4" /></Maybe></div>
                <Arr::<1>><div class="h-1 w-1" /></Arr>
                <Arr>
                    <div class="h-1 w-1" /><div class="h-1 w-1" /><div class="h-1 w-1" /><div class="h-1 w-1" />
                    <div class="h-1 w-1" /><div class="h-1 w-1" /><div class="h-1 w-1" /><div class="h-1 w-1" />
                    <div class="h-1 w-1" /><div class="h-1 w-1" /><div class="h-1 w-1" /><div class="h-1 w-1" />
                    <div class="h-1 w-1" /><div class="h-1 w-1" /><div class="h-1 w-1" /><div data-testid="sixteenth" class="h-1 w-1" />
                </Arr>
                <RenderProp>
                    {|n: &u32| tsx! { <div data-testid={format!("render-{n}")} class="h-4 w-4" /> }.into_any_element()}
                </RenderProp>
            </div>
        }
        .into_any_element()
    });
    for id in ["g1", "only", "one", "maybe-none", "maybe-some", "inside-maybe", "arr-1", "arr-16", "sixteenth", "render-7"] {
        at(cx, id);
    }
    assert_eq!(size(cx, "arr-16").0, 16. * 4.);
}

#[test]
fn shared_string_children_from_an_expression() {
    let owned = String::from("owned");
    assert_eq!(tsx! { <Cap>{owned}</Cap> }, "owned");
}

#[gpui::test]
fn children_over_a_spread(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        let base = GroupProps::builder().children(vec![tsx! { <div data-testid="from-spread" /> }.into_any_element()]).build();
        let kept = GroupProps::builder().children(vec![tsx! { <div data-testid="kept" class="h-4 w-4" /> }.into_any_element()]).build();
        tsx! {
            <div data-testid="root" class="flex flex-col">
                <Group {..base}><div data-testid="over" class="h-4 w-4" /></Group>
                <Group {..kept} />
            </div>
        }
        .into_any_element()
    });
    at(cx, "over");
    at(cx, "kept");
    assert!(cx.debug_bounds("from-spread").is_none(), "children replace the spread's");
}

#[gpui::test]
fn sixteen_children_into_a_vec(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        tsx! {
            <div data-testid="root">
                <Group>
                    <div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/>
                    <div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/>
                    <div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/>
                    <div class="h-1"/><div class="h-1"/><div class="h-1"/><div data-testid="last" class="h-1"/>
                </Group>
            </div>
        }
        .into_any_element()
    });
    at(cx, "last");
}

#[gpui::test]
fn seventeen_children_through_a_fragment(cx: &mut TestAppContext) {
    // Seventeen direct children have no `FromChildren` impl (see src/tsx.ui/fixtures/); a fragment
    // makes them a `Vec`.
    let cx = mount(cx, || {
        tsx! {
            <div data-testid="root" class="flex flex-col">
                <Group><>
                    <div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/>
                    <div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/>
                    <div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/>
                    <div class="h-1"/><div class="h-1"/><div class="h-1"/><div class="h-1"/>
                    <div class="h-1"/>
                </></Group>
            </div>
        }
        .into_any_element()
    });
    assert_eq!(size(cx, "root").1, 17. * 4.);
}

// Recursion.

#[derive(Props)]
pub struct TreeProps {
    pub depth: u32,
}

pub fn Tree(p: TreeProps) -> AnyElement {
    let id = SharedString::from(format!("tree-{}", p.depth));
    let depth = p.depth;
    tsx! {
        <div data-testid={id} class="pl-1">
            {..(depth > 0).then(|| tsx! { <Tree depth={depth - 1} /> })}
        </div>
    }
    .into_any_element()
}

#[gpui::test]
fn recursive_component(cx: &mut TestAppContext) {
    let cx = mount(cx, || tsx! { <div data-testid="root"><Tree depth={5} /></div> }.into_any_element());
    let (top, bottom) = (at(cx, "tree-5"), at(cx, "tree-0"));
    assert_eq!(f32::from(bottom.origin.x - top.origin.x), 5. * 4.);
}

// Attribute `children`.

#[test]
fn children_attribute_sets_the_prop() {
    assert_eq!(tsx! { <See children={Parts(vec!["attr".into()])} /> }, vec!["attr"]);
}

// Shadowing the macro's internal names.

#[test]
fn user_testid_binding_is_not_shadowed() {
    #![allow(unused_assignments)]
    let __testid = "mine";
    let mut seen = String::new();
    let _ = tsx! { <div data-testid="theirs">{ { seen = __testid.to_string(); "" } }</div> };
    assert_eq!(seen, "mine");
}

// Closures, match arms, iterator maps, other macros.

#[gpui::test]
fn tsx_in_expressions(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        let make = |id: &'static str| tsx! { <div data-testid={id} class="h-4 w-4" /> };
        let pick = |n: u8| match n {
            0 => tsx! { <div data-testid="zero" class="h-4 w-4" /> }.into_any_element(),
            _ => tsx! { <span data-testid="other" class="h-4 w-4">{n.to_string()}</span> }.into_any_element(),
        };
        let list = vec![tsx! { <div data-testid="in-vec" class="h-4 w-4" /> }.into_any_element()];
        let mapped: Vec<_> = ["m1", "m2"].into_iter().map(|id| tsx! { <div data-testid={id} class="h-4 w-4" /> }).collect();
        tsx! {
            <div data-testid="root" class="flex flex-col">
                {make("closure")}
                {pick(0)}
                {pick(1)}
                {..list}
                {..mapped}
                {..Some(tsx! { <div data-testid="option" class="h-4 w-4" /> })}
                <Group>{tsx! { <div data-testid="nested-macro" class="h-4 w-4" /> }}</Group>
            </div>
        }
        .into_any_element()
    });
    for id in ["closure", "zero", "other", "in-vec", "m1", "m2", "option", "nested-macro"] {
        at(cx, id);
    }
}

/// Compile-pass and compile-fail fixtures.
#[test]
fn fixtures_ui() {
    crate::test_support::set_theme();
    let cases = trybuild::TestCases::new();
    // `TSX_FIXTURE=fail_unknown_tag` runs one case.
    if let Ok(only) = std::env::var("TSX_FIXTURE") {
        let path = format!("src/tsx.ui/fixtures/{only}.rs");
        if only.starts_with("pass_") {
            cases.pass(path)
        } else {
            cases.compile_fail(path)
        }
        return;
    }
    cases.pass("src/tsx.ui/fixtures/pass_*.rs");
    cases.compile_fail("src/tsx.ui/fixtures/fail_*.rs");
}
