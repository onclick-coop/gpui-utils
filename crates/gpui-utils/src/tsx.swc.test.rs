//! swc 1.16.22's JSX cases (`swc_ecma_transforms_react` and the parser's `jsx` fixtures)
//! and Deno 2.9.8's, ported to `tsx!` as docs/test-inventory/swc-jsx.md and deno-jsx.md
//! plan. What must not compile is in src/tsx.ui/swc/. Each test names its original.

use gpui::{AnyElement, IntoElement, SharedString};
use gpui_utils::props::FromChildren;
use gpui_utils::{Props, tsx};

/// Text children as strings, so a test can check exactly what text `tsx!` passed.
#[derive(Default)]
pub struct Parts(pub Vec<String>);

macro_rules! parts {
    ($($n:ident),*) => {
        impl<$($n: ToString),*> FromChildren<($($n,)*)> for Parts {
            #[allow(unused_variables, non_snake_case)]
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

#[derive(Props)]
pub struct SeeProps {
    #[prop(default)]
    pub children: Parts,
}

#[allow(non_snake_case)]
pub fn See(props: SeeProps) -> Vec<String> {
    props.children.0
}

#[derive(Props)]
pub struct AttrProps {
    #[prop(into)]
    pub value: SharedString,
}

#[allow(non_snake_case)]
pub fn Attr(props: AttrProps) -> String {
    props.value.to_string()
}

/// Parser jsx/basic 11: text is read from the source, `@` included.
#[test]
fn at_sign_text() {
    assert_eq!(tsx! { <See>@test content</See> }, ["@test content"]);
}

/// Transform raw-arrow-text: `->` in text.
#[test]
fn arrow_text() {
    assert_eq!(tsx! { <See>hello -> there</See> }, ["hello -> there"]);
}

/// Parser issue-10635 and issue-10692: `=` as text.
#[test]
fn equals_text() {
    assert_eq!(tsx! { <See>a = b</See> }, ["a = b"]);
    assert_eq!(tsx! { <See>=</See> }, ["="]);
}

/// Parser issue-10601 and invalid_unpaired_gt: swc rejects a bare `>` in text; `tsx!` reads
/// text from the source and keeps it, a documented difference.
#[test]
fn greater_than_text() {
    assert_eq!(tsx! { <See>a > b</See> }, ["a > b"]);
}

/// Parser unexpected_token_did_you_mean_or_gt: TypeScript reads `<T>() => {}</T>` as a
/// generic arrow and rejects it; `tsx!` reads text from the source, as a `.jsx` file does.
#[test]
fn closure_like_text() {
    assert_eq!(tsx! { <See>() => {}</See> }, ["() => "]);
}

/// Parser basic 10, empty-expression-container, migrated_0000 to 0002, issue-2264, and
/// should-properly-handle-comments-adjacent-to-children: empty braces and comments are no child.
#[test]
fn empty_braces_and_comments_are_no_children() {
    assert!(tsx! { <See>{}</See> }.is_empty());
    assert!(tsx! { <See>{ }</See> }.is_empty());
    assert!(tsx! { <See>{  }</See> }.is_empty());
    assert!(tsx! { <See>{/* comment */}</See> }.is_empty());
    assert_eq!(tsx! { <See>{/* a */}x{/* b */}</See> }, ["x"]);
    assert_eq!(
        tsx! {
            <See>
                // a line comment
                x
            </See>
        },
        ["x"]
    );
}

/// html_entity_at_start_of_child, entity, nonentity, nonentity-decimal.
#[test]
fn entities_in_text() {
    assert_eq!(tsx! { <See>&nbsp;</See> }, ["\u{a0}"]);
    assert_eq!(tsx! { <See>&#55357;&#56832;</See> }, ["😀"]);
    assert_eq!(tsx! { <See>&#x1g4q9;</See> }, ["&#x1g4q9;"]);
    assert_eq!(tsx! { <See>&#1f4a9;</See> }, ["&#1f4a9;"]);
}

/// jsx_text_with_raw_entity_whitespace_matrix: whitespace written as an entity survives line
/// trimming; plain whitespace doesn't.
#[test]
fn entity_whitespace_survives_trimming() {
    let parts = tsx! {
        <See>
            &#32;foo&#32;
        </See>
    };
    assert_eq!(parts, [" foo "]);
    let parts = tsx! {
        <See>
            foo
        </See>
    };
    assert_eq!(parts, ["foo"]);
}

/// Parser basic 4 and 7, gt_in_attribute, rcurly_in_attribute, and
/// jsx_attr_str_preserves_line_terminators: attribute strings decode entities, keep unknown
/// ones as written, and keep `>`, `}`, and newlines.
#[test]
fn attribute_strings() {
    assert_eq!(tsx! { <Attr value=" " /> }, " ");
    assert_eq!(tsx! { <Attr value="&amp;" /> }, "&");
    assert_eq!(tsx! { <Attr value="&ampr;" /> }, "&ampr;");
    assert_eq!(tsx! { <Attr value="&#x0026;&#38;" /> }, "&&");
    assert_eq!(tsx! { <Attr value=">" /> }, ">");
    assert_eq!(tsx! { <Attr value="}" /> }, "}");
    // A newline inside an attribute string is kept.
    assert_eq!(tsx! { <Attr value="a\nb" /> }, "a\nb");
    assert_eq!(tsx! { <Attr value={" "} /> }, " ");
}

/// Transform fragment-1 to 6: empty, text-holding, and nested fragments, with mixed
/// children, render their children in order.
#[test]
fn fragments() {
    let empty: Vec<AnyElement> = tsx! { <></> };
    assert!(empty.is_empty());
    let nested: Vec<AnyElement> = tsx! { <><div /><><div /><div /></>{/* c */}<></></> };
    assert_eq!(nested.len(), 3);
    let text: Vec<AnyElement> = tsx! { <>"a"<span>b</span>c</> };
    assert_eq!(text.len(), 3);
}

/// Transform custom/issue-517 and 542: text with inline elements between, in order.
#[test]
fn text_around_inline_elements() {
    let element = tsx! { <p>Click <em>New melody</em> listen to what you have written</p> };
    let _ = element.into_any_element();
}

#[derive(Props)]
pub struct ViewProps {}

#[allow(non_snake_case)]
pub fn View(_props: ViewProps) -> impl IntoElement {
    gpui::div()
}

/// Deno run/_046_tsx and _047_jsx: a component with no props.
#[test]
fn component_without_props() {
    let _ = tsx! { <View /> };
    let _ = tsx! { <View></View> };
}

/// Deno's lint plugin cases: each JSX form parses (`<a.b/>` is `<a::B/>`, `<Foo<T>/>` is
/// `<Foo::<T>/>`, and the namespaced `a:b` attribute is n/a).
#[test]
fn deno_forms() {
    let _ = tsx! { <div /> };
    let _ = tsx! { <div></div> };
    let _ = tsx! { <div data-a></div> };
    let _ = tsx! { <div data-a="b" /> };
    let _ = tsx! { <div data-a={2} /> };
    let _ = tsx! { <div>foo{2.to_string()}</div> };
    let _ = tsx! { <View /> };
    let _: Vec<AnyElement> = tsx! { <></> };
    let _: Vec<AnyElement> = tsx! { <>foo{2.to_string()}</> };
}

/// Every case swc and TypeScript reject is a compile error here.
#[test]
fn swc_errors_fail_to_compile() {
    crate::test_support::set_theme();
    trybuild::TestCases::new().compile_fail("src/tsx.ui/swc/*.rs");
}
