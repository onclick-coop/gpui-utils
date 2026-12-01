//! The `routes!` parser and checks.

use super::*;

fn parse(source: &str) -> syn::Result<RoutesInput> {
    syn::parse_str::<RoutesInput>(source)
}

fn checked(source: &str) -> Result<RoutesInput, String> {
    let input = parse(source).map_err(|e| e.to_string())?;
    check(&input).map_err(|e| e.to_string())?;
    Ok(input)
}

#[test]
fn parses_the_tree_in_order() {
    let input = checked(
        r#"pub enum Page {
            playground: { title: "Showcase" },
            playground_switch: { title: "Switch", redirect: switch_variants, children: {
                switch_variants: {},
                switch_behavior: { title: "Behavior" },
            }},
            user: { params: { id, tab } },
        }"#,
    )
    .unwrap();
    assert_eq!(input.name, "Page");
    let keys: Vec<String> = input.routes.iter().map(|r| r.key.to_string()).collect();
    assert_eq!(keys, ["playground", "playground_switch", "switch_variants", "switch_behavior", "user"]);
    let variants: Vec<String> = input.routes.iter().map(|r| r.variant().to_string()).collect();
    assert_eq!(variants, ["Playground", "PlaygroundSwitch", "SwitchVariants", "SwitchBehavior", "User"]);
    assert_eq!(input.routes[2].parent, Some(1));
    assert_eq!(input.routes[3].parent, Some(1));
    assert_eq!(input.routes[1].redirect.as_ref().unwrap(), "switch_variants");
    assert_eq!(input.routes[0].title.as_ref().unwrap().value(), "Showcase");
    let params: Vec<String> = input.routes[4].params.iter().map(|p| p.to_string()).collect();
    assert_eq!(params, ["id", "tab"]);
}

#[test]
fn rejects_bad_trees() {
    let cases = [
        ("enum P { a: {}, a: {} }", "`a` is defined twice"),
        ("enum P { a: { children: { a: {} } } }", "`a` is defined twice"),
        ("enum P { a: { redirect: b } }", "redirects to `b`, which isn't a route"),
        ("enum P { a: { redirect: b }, b: { redirect: a } }", "the redirects loop: a -> b -> a"),
        ("enum P { a: { redirect: a } }", "the redirects loop: a -> a"),
        ("enum P { a: { redirect: b }, b: { params: { id } } }", "needs params a redirect can't supply"),
        ("enum P { a: { params: { id }, children: { b: {} } } }", "takes params, so it can't have children"),
        ("enum P { a: { params: { id, id } } }", "the param `id` is listed twice"),
        ("enum P { a: { path: \"/a\" } }", "unknown field `path`"),
        ("enum P {}", "at least one route"),
        ("enum P { foo_bar: {}, foo__bar: {} }", "both become the variant `FooBar`"),
        ("enum P { a: { title: \"A\", title: \"B\" } }", "`title` is given twice"),
        ("enum P { self: {} }", "expected identifier"),
    ];
    for (source, message) in cases {
        let error = checked(source).err().unwrap_or_else(|| panic!("{source} should fail"));
        assert!(error.contains(message), "{source}: {error}");
    }
}

#[test]
fn a_redirect_chain_without_a_loop_is_fine() {
    checked("enum P { a: { redirect: b }, b: { redirect: c }, c: {} }").unwrap();
}
