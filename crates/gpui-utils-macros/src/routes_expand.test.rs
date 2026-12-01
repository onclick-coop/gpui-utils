//! What `routes!` writes for a config.

use super::*;

fn expand_str(source: &str) -> syn::Result<String> {
    let input = syn::parse_str::<RoutesInput>(source)?;
    Ok(expand(input)?.to_string().replace(' ', ""))
}

#[test]
fn writes_the_enum_and_its_methods() {
    let out = expand_str(
        r#"pub enum Page {
            home: { title: "Home" },
            switch: { redirect: switch_variants, children: { switch_variants: {} } },
            user: { params: { id } },
        }"#,
    )
    .unwrap();
    assert!(out.contains("pubenumPage{Home,Switch,SwitchVariants,User{id:::gpui_utils::gpui::SharedString},}"), "{out}");
    assert!(out.contains("Page::User{..}=>\"user\""), "a route with params matches whatever they hold: {out}");
    assert!(out.contains("Page::SwitchVariants=>::core::option::Option::Some(Page::Switch)"), "the parent: {out}");
    assert!(out.contains("Page::Switch=>::core::option::Option::Some(Page::SwitchVariants)"), "the redirect: {out}");
    assert!(out.contains("Page::Home=>::core::option::Option::Some(\"Home\")"), "the title: {out}");
    assert!(out.contains("impl::gpui_utils::router::RoutesforPage"), "{out}");
}

#[test]
fn a_bad_tree_is_an_error() {
    let error = expand_str("enum Page { a: { redirect: b } }").unwrap_err();
    assert!(error.to_string().contains("which isn't a route"), "{error}");
}
