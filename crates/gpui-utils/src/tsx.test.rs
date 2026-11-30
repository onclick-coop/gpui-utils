//! `tsx!` renders elements, attributes, classes, and children as the equivalent GPUI calls.

use gpui::{Context, IntoElement, Render, TestAppContext, Window, px};
use gpui_utils::tsx;

struct View {
    items: Vec<&'static str>,
}

impl Render for View {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let label = "Email notifications";
        let rows = self.items.iter().map(|item| tsx! { <li data-testid={*item} class="h-4">{*item}</li> });
        tsx! {
            <div id="root" class="flex flex-col gap-4 p-4" role="group" aria-label="Settings" data-testid="root">
                <span class="text-sm text-zinc-100" data-testid="label">{label}</span>
                <ul data-testid="list" class="flex flex-col">
                    {..rows}
                </ul>
                <>
                    <div data-testid="first" class="h-8 w-8" />
                    <div data-testid="second" class="h-8 w-8" />
                </>
                <p data-testid="text">
                    Hello &amp; welcome
                </p>
            </div>
        }
    }
}

#[gpui::test]
fn renders_elements_children_and_classes(cx: &mut TestAppContext) {
    let (_view, cx) = cx.add_window_view(|_, _| View { items: vec!["one", "two", "three"] });
    cx.run_until_parked();
    for id in ["root", "label", "list", "one", "two", "three", "first", "second", "text"] {
        assert!(cx.debug_bounds(id).is_some(), "{id} not rendered");
    }
    // `h-8 w-8` at a 4px step is 32px square.
    let first = cx.debug_bounds("first").unwrap();
    assert_eq!((first.size.width, first.size.height), (px(32.), px(32.)));
    // Fragment children are flattened into the parent: `second` sits below `first`, 16px apart (gap-4).
    let second = cx.debug_bounds("second").unwrap();
    assert_eq!(second.origin.y - first.origin.y, px(32. + 16.));
    // Each list row is 16px tall (h-4), stacked.
    let (one, two) = (cx.debug_bounds("one").unwrap(), cx.debug_bounds("two").unwrap());
    assert_eq!(two.origin.y - one.origin.y, px(16.));
}

mod components {
    use gpui::{AnyElement, IntoElement, SharedString};
    use gpui_utils::{Props, tsx};

    #[derive(Clone, Copy, Default, PartialEq, Debug)]
    pub enum Size {
        Sm,
        #[default]
        Md,
    }

    #[derive(Props)]
    pub struct BadgeProps {
        #[prop(into)]
        pub label: SharedString,
        #[prop(default)]
        pub size: Size,
        #[prop(default = false)]
        pub active: bool,
        #[prop(default)]
        pub children: Vec<AnyElement>,
    }

    /// A small component, named like its tag.
    #[allow(non_snake_case)]
    pub fn Badge(props: BadgeProps) -> impl IntoElement {
        let height = if props.size == Size::Sm { "h-4" } else { "h-8" };
        let _ = height;
        let id = SharedString::from(format!("badge-{}", props.label));
        tsx! {
            <div data-testid={id} class="flex w-8">
                {..props.children}
            </div>
        }
    }
}

struct WithComponents;

impl Render for WithComponents {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        use components::{Badge, BadgeProps, Size};
        tsx! {
            <div id="root" class="flex flex-col">
                <Badge label="plain" />
                <Badge label="small" size={Size::Sm} active />
                <Badge label="nested">
                    <div data-testid="child" class="h-4 w-4" />
                </Badge>
            </div>
        }
    }
}

#[gpui::test]
fn renders_components_with_typed_props(cx: &mut TestAppContext) {
    let (_view, cx) = cx.add_window_view(|_, _| WithComponents);
    cx.run_until_parked();
    for id in ["badge-plain", "badge-small", "badge-nested", "child"] {
        assert!(cx.debug_bounds(id).is_some(), "{id} not rendered");
    }
    let builder = components::BadgeProps::builder().label("x").build();
    assert_eq!((builder.size, builder.active), (components::Size::Md, false), "defaults fill optional props");
}

/// Each error TypeScript or a TSX parser reports is a compile error here too.
#[test]
fn errors_fail_to_compile() {
    crate::test_support::set_theme();
    let cases = trybuild::TestCases::new();
    cases.compile_fail("src/tsx.ui/basics/*.rs");
}

#[test]
fn spreads_start_from_props_and_attributes_override() {
    use components::{BadgeProps, Size};
    let base = BadgeProps::builder().label("base").size(Size::Sm).build();
    let props = components::BadgePropsBuilder::from(base).with_active(true).build();
    assert_eq!((props.label.as_ref(), props.size, props.active), ("base", Size::Sm, true));
}

struct WithSpread;

impl Render for WithSpread {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        use components::{Badge, BadgeProps};
        let shared = BadgeProps::builder().label("spread").build();
        tsx! {
            <div id="root">
                <Badge {..shared} active>
                    <div data-testid="spread-child" class="h-4 w-4" />
                </Badge>
            </div>
        }
    }
}

#[gpui::test]
fn renders_a_spread_component(cx: &mut TestAppContext) {
    let (_view, cx) = cx.add_window_view(|_, _| WithSpread);
    cx.run_until_parked();
    assert!(cx.debug_bounds("badge-spread").is_some());
    assert!(cx.debug_bounds("spread-child").is_some());
}

mod typed_children {
    use gpui::{AnyElement, IntoElement, SharedString};
    use gpui_utils::{Props, tsx};

    pub struct User {
        pub name: &'static str,
    }

    #[derive(Props)]
    pub struct OneProps {
        pub children: AnyElement,
    }
    #[allow(non_snake_case)]
    pub fn One(props: OneProps) -> impl IntoElement {
        tsx! { <div data-testid="one">{props.children}</div> }
    }

    #[derive(Props)]
    pub struct PairProps {
        pub children: [AnyElement; 2],
    }
    #[allow(non_snake_case)]
    pub fn Pair(props: PairProps) -> impl IntoElement {
        let [left, right] = props.children;
        tsx! { <div data-testid="pair" class="flex">{left}{right}</div> }
    }

    #[derive(Props)]
    pub struct FetchUserProps {
        pub children: Box<dyn Fn(&User) -> AnyElement>,
    }
    #[allow(non_snake_case)]
    pub fn FetchUser(props: FetchUserProps) -> impl IntoElement {
        let user = User { name: "ada" };
        tsx! { <div data-testid="fetch">{(props.children)(&user)}</div> }
    }

    #[derive(Props)]
    pub struct TitleProps {
        pub children: SharedString,
    }
    #[allow(non_snake_case)]
    pub fn Title(props: TitleProps) -> impl IntoElement {
        let id = SharedString::from(format!("title-{}", props.children));
        tsx! { <div data-testid={id}>{props.children}</div> }
    }
}

struct WithTypedChildren;

impl Render for WithTypedChildren {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        use typed_children::*;
        tsx! {
            <div id="root" class="flex flex-col">
                <One><div data-testid="only" class="h-4 w-4" /></One>
                <Pair>
                    <div data-testid="left" class="h-4 w-4" />
                    <div data-testid="right" class="h-4 w-4" />
                </Pair>
                <FetchUser>
                    {|user: &User| tsx! { <div data-testid={user.name} class="h-4" /> }.into_any_element()}
                </FetchUser>
                <Title>Hello</Title>
            </div>
        }
    }
}

#[gpui::test]
fn children_take_the_type_the_component_declares(cx: &mut TestAppContext) {
    let (_view, cx) = cx.add_window_view(|_, _| WithTypedChildren);
    cx.run_until_parked();
    for id in ["one", "only", "pair", "left", "right", "fetch", "ada", "title-Hello"] {
        assert!(cx.debug_bounds(id).is_some(), "{id} not rendered");
    }
}
