//! Vue's JSX tests (`vuejs/babel-plugin-jsx` 3.0.0, `packages/babel-plugin-jsx/test/`),
//! ported to `tsx!` as docs/test-inventory/vue-jsx.md plans. Each test names the original.
//! `v-model`, `v-show`, and `v-text` port in the form Vue compiles them to: a value prop and
//! an `onUpdate*` callback, a conditional `hidden` class, and a text child.

use gpui::{AnyElement, Context, Entity, IntoElement, Modifiers, Render, SharedString, TestAppContext, Window, prelude::*, px};
use gpui_utils::{Props, tsx};

/// `onUpdate:value`'s handler, which `v-model` compiles to.
type OnUpdate = Box<dyn Fn(u32, &mut Window, &mut gpui::App)>;

/// Renders `view` and returns the test context.
fn render<V: Render + 'static>(cx: &mut TestAppContext, view: impl FnOnce() -> V) -> (Entity<V>, &mut gpui::VisualTestContext) {
    let (entity, cx) = cx.add_window_view(|_, _| view());
    cx.run_until_parked();
    (entity, cx)
}

// --- index.test.tsx: Transform JSX ---

struct RenderFunction;
impl Render for RenderFunction {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        tsx! { <div data-testid="text">123</div> }
    }
}

/// should render with render function / should render with setup
#[gpui::test]
fn should_render_with_render_function(cx: &mut TestAppContext) {
    let (_, cx) = render(cx, || RenderFunction);
    let bounds = cx.debug_bounds("text").expect("rendered");
    assert!(bounds.size.height > px(0.), "the text child gives the element height");
}

struct Attrs {
    id: &'static str,
}
impl Render for Attrs {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let id = self.id;
        tsx! {
            <div id="hi" data-testid="hi" aria-label="">
                <span data-testid={id}>{id}</span>
            </div>
        }
    }
}

/// Extracts attrs / Binds attrs / empty string
#[gpui::test]
fn extracts_and_binds_attrs(cx: &mut TestAppContext) {
    let (_, cx) = render(cx, || Attrs { id: "foo" });
    assert!(cx.debug_bounds("hi").is_some());
    assert!(cx.debug_bounds("foo").is_some(), "the bound value names the child");
}

struct Fragments;
impl Render for Fragments {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        tsx! {
            <div id="root" class="flex flex-col">
                <>
                    <div data-testid="first" class="h-4" />
                    <div data-testid="second" class="h-4" />
                </>
            </div>
        }
    }
}

/// Fragment: children render in order.
#[gpui::test]
fn fragment(cx: &mut TestAppContext) {
    let (_, cx) = render(cx, || Fragments);
    let (first, second) = (cx.debug_bounds("first").unwrap(), cx.debug_bounds("second").unwrap());
    assert!(second.origin.y > first.origin.y);
}

mod a {
    use gpui::IntoElement;
    use gpui_utils::{Props, tsx};

    #[derive(Props)]
    pub struct BProps {}

    #[allow(non_snake_case)]
    pub fn B(_props: BProps) -> impl IntoElement {
        tsx! { <div data-testid="nested-b">123</div> }
    }
}

struct Nested;
impl Render for Nested {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        tsx! { <div id="root"><a::B /></div> }
    }
}

/// nested component: `<A.B />` is a path, `<a::B />`.
#[gpui::test]
fn nested_component(cx: &mut TestAppContext) {
    let (_, cx) = render(cx, || Nested);
    assert!(cx.debug_bounds("nested-b").is_some());
}

struct MergeClass;
impl Render for MergeClass {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let wide = |el: gpui::Stateful<gpui::Div>| el.w(px(48.));
        tsx! { <div data-testid="merged" class="h-8" class={wide} /> }
    }
}

/// Merge class: a class string and a class value both apply.
#[gpui::test]
fn merge_class(cx: &mut TestAppContext) {
    let (_, cx) = render(cx, || MergeClass);
    let bounds = cx.debug_bounds("merged").unwrap();
    assert_eq!((bounds.size.width, bounds.size.height), (px(48.), px(32.)));
}

struct SpreadChild {
    items: Vec<&'static str>,
}
impl Render for SpreadChild {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let items = self.items.clone();
        tsx! {
            <div id="root">
                {..items.into_iter().map(|item| tsx! { <span data-testid={item}>{item}</span> })}
            </div>
        }
    }
}

/// JSXSpreadChild: `{[...a]}` renders each item.
#[gpui::test]
fn jsx_spread_child(cx: &mut TestAppContext) {
    let (_, cx) = render(cx, || SpreadChild { items: vec!["1", "2"] });
    assert!(cx.debug_bounds("1").is_some() && cx.debug_bounds("2").is_some());
}

// --- index.test.tsx: slots, spread props, and variables outside slots ---

#[derive(Props)]
pub struct SlotsProps {
    /// A named slot: `v-slots={{ foo: (val) => val }}` is a function prop.
    pub foo: Box<dyn Fn(&str) -> AnyElement>,
    #[prop(default)]
    pub children: Vec<AnyElement>,
}

#[allow(non_snake_case)]
pub fn Slots(props: SlotsProps) -> impl IntoElement {
    tsx! {
        <div data-testid="slots">
            {..props.children}
            {(props.foo)("val")}
        </div>
    }
}

struct WithSlots;
impl Render for WithSlots {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let foo: Box<dyn Fn(&str) -> AnyElement> =
            Box::new(|val| tsx! { <span data-testid={SharedString::from(val.to_owned())}>{val.to_owned()}</span> }.into_any_element());
        tsx! {
            <div id="root">
                <Slots foo={foo}>
                    <span data-testid="default">default</span>
                </Slots>
            </div>
        }
    }
}

/// slots: with default / without default.
#[gpui::test]
fn slots_with_default(cx: &mut TestAppContext) {
    let (_, cx) = render(cx, || WithSlots);
    for id in ["slots", "default", "val"] {
        assert!(cx.debug_bounds(id).is_some(), "{id} not rendered");
    }
}

#[derive(Props)]
pub struct LabelProps {
    #[prop(into)]
    pub id: SharedString,
    #[prop(default)]
    pub wide: bool,
}

#[allow(non_snake_case)]
pub fn Label(props: LabelProps) -> impl IntoElement {
    let width = if props.wide { 64. } else { 16. };
    tsx! { <div data-testid={props.id} class="h-4" class={move |el: gpui::Stateful<gpui::Div>| el.w(px(width))} /> }
}

struct SpreadProps;
impl Render for SpreadProps {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let props = LabelProps::builder().id("spread").build();
        tsx! { <div id="root"><Label {..props} wide /></div> }
    }
}

/// Spread (single object expression) / Spread (mixed): attributes after a spread override it.
#[gpui::test]
fn spread_then_attributes(cx: &mut TestAppContext) {
    let (_, cx) = render(cx, || SpreadProps);
    assert_eq!(cx.debug_bounds("spread").unwrap().size.width, px(64.));
}

struct Stored;
impl Render for Stored {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let stored = tsx! { <span data-testid="stored">2</span> };
        tsx! { <div id="root">{stored}</div> }
    }
}

/// reassign variable as component / forwarded: an element built earlier renders as a child.
#[gpui::test]
fn stored_element_as_child(cx: &mut TestAppContext) {
    let (_, cx) = render(cx, || Stored);
    assert!(cx.debug_bounds("stored").is_some());
}

// --- PatchFlags and v-show: state that changes after a click ---

struct Toggle {
    visible: bool,
    clicks: u32,
}
impl Render for Toggle {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let on_click = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut gpui::App| {
            view.update(cx, |toggle, cx| {
                toggle.visible = false;
                toggle.clicks += 1;
                cx.notify();
            })
            .ok();
        };
        // v-show={visible}: the element stays, hidden by a class while false.
        let shown = |visible: bool| move |el: gpui::Stateful<gpui::Div>| if visible { el } else { el.invisible() };
        let label = SharedString::from(format!("clicks-{}", self.clicks));
        tsx! {
            <div id="root" class="flex flex-col">
                <div data-testid="button" class="h-8 w-8" onClick={on_click} />
                <div data-testid="shown" class="h-8 w-8" class={shown(self.visible)}>NEED_PATCH</div>
                <span data-testid={label.clone()}>{label}</span>
            </div>
        }
    }
}

/// props (v-show hides after a click) / #728 (a prop from state updates after the handler).
#[gpui::test]
fn state_updates_after_a_click(cx: &mut TestAppContext) {
    let (view, cx) = render(cx, || Toggle { visible: true, clicks: 0 });
    assert!(cx.debug_bounds("clicks-0").is_some());
    let button = cx.debug_bounds("button").unwrap();
    cx.simulate_click(button.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(!view.read_with(cx, |t, _| t.visible));
    assert!(cx.debug_bounds("clicks-1").is_some(), "the label follows the state");
}

// --- v-model.test.tsx and v-models.test.tsx, as Vue compiles them ---

#[derive(Props)]
pub struct CounterProps {
    pub value: u32,
    /// `onUpdate:value`, which `v-model:value` compiles to.
    pub on_update_value: OnUpdate,
    /// `valueModifiers`, as `v-model:value_double` passes `{ double: true }`.
    #[prop(default)]
    pub double: bool,
}

#[allow(non_snake_case)]
pub fn Counter(props: CounterProps) -> impl IntoElement {
    let shown = if props.double { props.value * 2 } else { props.value };
    let on_update = props.on_update_value;
    let id = SharedString::from(format!("count-{shown}"));
    tsx! {
        <div data-testid={id} class="h-8 w-8" onClick={move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut gpui::App| on_update(3, window, cx)} />
    }
}

struct Model {
    foo: u32,
    double: bool,
}
impl Render for Model {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let on_update: OnUpdate = Box::new(move |value, _, cx| {
            view.update(cx, |model, cx| {
                model.foo = value;
                cx.notify();
            })
            .ok();
        });
        tsx! {
            <div id="root">
                <Counter value={self.foo} onUpdateValue={on_update} double={self.double} />
            </div>
        }
    }
}

/// Named model: `v-model:value={foo}` shows the value and writes back the emitted one.
#[gpui::test]
fn named_model(cx: &mut TestAppContext) {
    let (view, cx) = render(cx, || Model { foo: 0, double: false });
    assert!(cx.debug_bounds("count-0").is_some());
    view.update(cx, |model, cx| {
        model.foo += 1;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("count-1").is_some());
    let bounds = cx.debug_bounds("count-1").unwrap();
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("count-3").is_some());
}

/// underscore modifier should work in custom component / named model and underscore modifier:
/// the modifier reaches the child, which doubles what it shows.
#[gpui::test]
fn model_with_a_modifier(cx: &mut TestAppContext) {
    let (view, cx) = render(cx, || Model { foo: 1, double: true });
    assert!(cx.debug_bounds("count-2").is_some());
    view.update(cx, |model, cx| {
        model.foo += 1;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("count-4").is_some());
    let bounds = cx.debug_bounds("count-4").unwrap();
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("count-6").is_some());
}
