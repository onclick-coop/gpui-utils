//! TypeScript 5.6.3's JSX conformance cases (`cases/conformance/jsx/` in its test suite), ported to
//! `tsx!` as docs/test-inventory/typescript-jsx.md plans: what must compile is here, and
//! what must not is in src/tsx.ui/typescript/, run by `typescript_errors_fail_to_compile`. Each
//! test names its original file.

use gpui::{AnyElement, Context, IntoElement, Render, SharedString, TestAppContext, Window, prelude::*, px};
use gpui_utils::{Props, tsx};

/// A callback prop that takes a string and returns a count.
type Callback = Box<dyn Fn(&str) -> usize>;

#[derive(Props)]
pub struct Test1Props {
    #[prop(default)]
    pub x: Option<i32>,
    #[prop(default, into)]
    pub s: Option<SharedString>,
    #[prop(default)]
    pub n: bool,
    /// `var` in the original: a keyword-named prop, a raw identifier in Rust.
    #[prop(default)]
    pub r#type: Option<&'static str>,
    #[prop(default)]
    pub c1: Option<Callback>,
}

#[allow(non_snake_case)]
pub fn Test1(props: Test1Props) -> impl IntoElement {
    let _ = (props.x, props.s, props.n, props.r#type, props.c1.map(|f| f("abc")));
    gpui::div()
}

/// tsxAttributeResolution1, 6, 7: right types, optional props left out, boolean shorthand,
/// `data-*` attributes with any value, and a keyword-named prop.
#[test]
fn attribute_resolution() {
    let _ = tsx! { <Test1 x={0} /> };
    let _ = tsx! { <Test1 /> };
    let _ = tsx! { <Test1 n /> };
    let _ = tsx! { <Test1 n={false} s="x" /> };
    let _ = tsx! { <Test1 type="submit" /> };
}

#[derive(Props)]
pub struct CallbackProps {
    pub c1: Box<dyn Fn(&str) -> usize>,
}

#[allow(non_snake_case)]
pub fn Callback(props: CallbackProps) -> impl IntoElement {
    let _ = (props.c1)("abc");
    gpui::div()
}

/// tsxAttributeResolution2, 4: a callback's parameter type is inferred from the prop.
#[test]
fn callback_parameters_are_inferred() {
    let _ = tsx! { <Callback c1={|x| x.len()} /> };
}

#[derive(Props)]
pub struct PoisonedProps {
    #[prop(into)]
    pub x: SharedString,
    pub y: i32,
}

#[allow(non_snake_case)]
pub fn Poisoned(props: PoisonedProps) -> impl IntoElement {
    let _ = (props.x, props.y);
    gpui::div()
}

/// tsxAttributeResolution3, tsxSpreadAttributesResolution3, 9: a spread of the props type,
/// with attributes after it overriding.
#[test]
fn spreads_of_the_props_type() {
    let obj = PoisonedProps::builder().x("hello world").y(2).build();
    let _ = tsx! { <Poisoned {..obj} /> };
    let obj = PoisonedProps::builder().x("hello").y(2).build();
    let _ = tsx! { <Poisoned {..obj} x="ok" /> };
}

#[derive(Props)]
pub struct InferParamProps<T: Clone + 'static> {
    pub values: Vec<T>,
    pub select_handler: Box<dyn Fn(T)>,
}

#[allow(non_snake_case)]
pub fn InferParam<T: Clone + 'static>(props: InferParamProps<T>) -> impl IntoElement {
    if let Some(first) = props.values.first() {
        (props.select_handler)(first.clone());
    }
    gpui::div()
}

/// tsxStatelessFunctionComponentsWithTypeArguments1, checkJsxGenericTagHasCorrectInferences:
/// a generic component infers its type from one prop and types a callback with it.
#[test]
fn generic_components_infer_their_types() {
    let _ = tsx! { <InferParam values={vec![1, 2, 3, 4]} selectHandler={|val: i32| { let _ = val + 1; }} /> };
    let _ = tsx! { <InferParam values={vec!["a"]} selectHandler={|val: &str| { let _ = val.len(); }} /> };
}

#[derive(Props)]
pub struct MyCompProps<P: 'static> {
    pub a: P,
}

#[allow(non_snake_case)]
pub fn MyComp<P: 'static>(props: MyCompProps<P>) -> impl IntoElement {
    let _ = props.a;
    gpui::div()
}

/// tsxTypeArgumentResolution: explicit type arguments on a tag.
#[test]
fn explicit_type_arguments() {
    let _ = tsx! { <MyComp::<i32> a={10} /> };
    let _ = tsx! { <MyComp::<&str> a="hi" /> };
}

#[derive(Props)]
pub struct GreetProps {
    #[prop(default)]
    pub name: Option<&'static str>,
}

/// tsxSfcReturnNull: a component may render nothing.
#[allow(non_snake_case)]
pub fn Greet(props: GreetProps) -> Option<AnyElement> {
    props.name.map(|name| gpui::div().child(name).into_any_element())
}

#[test]
fn components_may_render_nothing() {
    let _ = tsx! { <Greet /> };
    let _ = tsx! { <Greet name="me" /> };
}

/// tsxCorrectlyParseLessThanComparison1: `<` outside the markup is a comparison.
#[test]
fn less_than_outside_markup() {
    let id = 0;
    let element = if id < 1 { Some(tsx! { <div /> }) } else { None };
    assert!(element.is_some());
}

/// tsxOpeningClosingNames: the closing tag may space its path differently.
#[test]
fn closing_tag_paths() {
    let _ = tsx! { <div><gpui_typescript_paths::Inner>foo</gpui_typescript_paths :: Inner></div> };
}

mod gpui_typescript_paths {
    use gpui::{AnyElement, IntoElement, prelude::*};
    use gpui_utils::Props;

    #[derive(Props)]
    pub struct InnerProps {
        #[prop(default)]
        pub children: Vec<AnyElement>,
    }

    #[allow(non_snake_case)]
    pub fn Inner(props: InnerProps) -> impl IntoElement {
        gpui::div().children(props.children)
    }
}

struct Whitespace;
impl Render for Whitespace {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        tsx! {
            <div id="root" class="flex flex-col">
                <div data-testid="kept">  3  </div>
                <div data-testid="joined">
                    foo
                    bar
                </div>
                <div data-testid="entity">&amp;&nbsp;&#123;</div>
            </div>
        }
    }
}

/// tsxReactEmitWhitespace, tsxReactEmitEntities: text follows JSX's rules (asserted on the
/// text itself in the macros crate's `jsx_text_rules`); here the children render.
#[gpui::test]
fn whitespace_and_entities_render(cx: &mut TestAppContext) {
    let (_view, cx) = cx.add_window_view(|_, _| Whitespace);
    cx.run_until_parked();
    for id in ["kept", "joined", "entity"] {
        assert!(cx.debug_bounds(id).is_some_and(|b| b.size.height > px(0.)), "{id}");
    }
}

/// Each type error TypeScript reports for these files is a compile error here.
#[test]
fn typescript_errors_fail_to_compile() {
    crate::test_support::set_theme();
    let cases = trybuild::TestCases::new();
    cases.compile_fail("src/tsx.ui/typescript/*.rs");
}
