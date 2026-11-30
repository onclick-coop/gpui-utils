//! Vue core 3.5.45's JSX type tests (`packages-private/dts-test/*.test-d.tsx`), ported to
//! `tsx!` as docs/test-inventory/vue-core.md plans: what must type-check is here, and each
//! `@ts-expect-error` is a compile-fail case in src/tsx.ui/vue_core/.

use gpui::{IntoElement, ParentElement, SharedString};
use gpui_utils::{Props, tsx};

#[derive(Props)]
pub struct FooProps {
    pub foo: i32,
}

/// functionalComponent: `const Foo = (props: { foo: number }) => ...`.
#[allow(non_snake_case)]
pub fn Foo(props: FooProps) -> impl IntoElement {
    gpui::div().child(props.foo.to_string())
}

#[derive(Props)]
pub struct BarProps {
    pub foo: i32,
    /// `emits: { update: (value: number) => ... }`, as Vue compiles it: an `onUpdate` prop.
    pub on_update: Option<Box<dyn Fn(i32)>>,
}

#[allow(non_snake_case)]
pub fn Bar(props: BarProps) -> impl IntoElement {
    if let Some(update) = props.on_update {
        update(props.foo);
    }
    gpui::div()
}

/// functionalComponent: props and emits as typed props.
#[test]
fn functional_components() {
    let _ = tsx! { <Foo foo={1} /> };
    let _ = tsx! { <Bar foo={1} onUpdate={|value| { let _: i32 = value; }} /> };
    let _ = tsx! { <Bar foo={1} /> };
}

#[derive(Props)]
pub struct MyComponentProps {
    #[prop(into)]
    pub a_p1: SharedString,
    #[prop(default)]
    pub a_p2: bool,
    #[prop(default = 1)]
    pub b_p1: i32,
    #[prop(default)]
    pub b_p2: Vec<i32>,
    #[prop(into)]
    pub z: SharedString,
    #[prop(into)]
    pub class: Option<SharedString>,
}

#[allow(non_snake_case)]
pub fn MyComponent(props: MyComponentProps) -> impl IntoElement {
    let _ = (props.a_p1, props.a_p2, props.b_p1, props.b_p2, props.z, props.class);
    gpui::div()
}

/// defineComponent "Test TSX": camelCase props, boolean shorthand, defaults, and a declared
/// `class` prop (Vue's AllowedComponentProps; here a component takes `class` only if it says so).
#[test]
fn define_component_props() {
    let _ = tsx! { <MyComponent aP1={"aP"} aP2 bP1={1} bP2={vec![1, 2]} z={"z"} /> };
    let _ = tsx! { <MyComponent aP1="aP" z="z" /> };
    let _ = tsx! { <MyComponent aP1="aP" z="z" class={"foo"} /> };
}

/// defineComponent `<Parent {...child.$props} />`: a spread of the props type.
#[test]
fn spread_of_props() {
    let props = MyComponentProps::builder().a_p1("a").z("z").build();
    let _ = tsx! { <MyComponent {..props} /> };
}

#[derive(Props)]
pub struct CompProps<T: 'static> {
    pub msg: T,
    pub list: Vec<T>,
}

#[allow(non_snake_case)]
pub fn Comp<T: 'static>(props: CompProps<T>) -> impl IntoElement {
    let _ = (props.msg, props.list);
    gpui::div()
}

/// defineComponent and componentInstance "Generic component": the type comes from the props.
#[test]
fn generic_components() {
    let _ = tsx! { <Comp msg="fse" list={vec!["foo"]} /> };
    let _ = tsx! { <Comp msg={123} list={vec![123]} /> };
}

/// tsx.test-d: elements with text, ids, and a class string.
#[test]
fn elements() {
    let _ = tsx! { <div /> };
    let _ = tsx! { <div id="foo" /> };
    let _ = tsx! { <div>hello</div> };
    let _ = tsx! { <div class={"flex"} /> };
}

/// Each `@ts-expect-error` is a compile error here.
#[test]
fn vue_core_errors_fail_to_compile() {
    crate::test_support::set_theme();
    trybuild::TestCases::new().compile_fail("src/tsx.ui/vue_core/*.rs");
}
