//! The router's history, redirects and resolved routes, after Vue Router's own behavior,
//! and the route configs `routes!` rejects.

use gpui::{Context, IntoElement, Render, TestAppContext, Window, div};
use gpui_utils::router::{self, CurrentRoute, Routes};
use gpui_utils::routes;
use std::cell::Cell;
use std::rc::Rc;

routes! {
    enum Page {
        home: { title: "Showcase" },
        switch: { title: "Switch", redirect: switch_variants, children: {
            switch_variants: {},
            switch_behavior: { title: "Behavior" },
        }},
        button: { title: "Button" },
        user: { title: "User", params: { id } },
    }
}

fn name(cx: &gpui::App) -> &'static str {
    router::current::<Page>(cx).route.name()
}

#[test]
fn the_enum_knows_its_routes() {
    assert_eq!(Page::SwitchVariants.name(), "switch_variants");
    assert_eq!(Page::Switch.title(), Some("Switch"));
    assert_eq!(Page::SwitchVariants.title(), None);
    assert_eq!(Page::SwitchBehavior.parent(), Some(Page::Switch));
    assert_eq!(Page::Home.parent(), None);
    assert_eq!(Page::Switch.redirect(), Some(Page::SwitchVariants));
    assert_eq!(Page::User { id: "7".into() }.name(), "user");
    assert_eq!(<Page as Routes>::name(&Page::Button), "button");
}

#[gpui::test]
fn push_back_forward_and_replace(cx: &mut TestAppContext) {
    cx.update(|cx| {
        router::init(Page::Home, cx);
        router::push(Page::Button, cx);
        router::push(Page::User { id: "7".into() }, cx);
        assert_eq!(name(cx), "user");
        router::back(cx);
        assert_eq!(name(cx), "button");
        router::forward(cx);
        assert_eq!(name(cx), "user");
        router::back(cx);
        router::push(Page::Home, cx);
        router::forward(cx);
        assert_eq!(name(cx), "home", "a push drops the forward entries");
        router::replace(Page::User { id: "7".into() }, cx);
        router::back(cx);
        assert_eq!(name(cx), "button", "replace doesn't add an entry");
        router::back(cx);
        router::back(cx);
        assert_eq!(name(cx), "home", "back stops at the first entry");
        assert!(!router::router::<Page>(cx).read(cx).can_go_back());
        router::go(2, cx);
        assert_eq!(name(cx), "user", "go moves several entries");
        router::go(5, cx);
        assert_eq!(name(cx), "user", "go past the end changes nothing");
    });
}

#[gpui::test]
fn redirects_children_matched_and_titles(cx: &mut TestAppContext) {
    cx.update(|cx| {
        router::init(Page::Home, cx);
        router::push(Page::Switch, cx);
        let route: CurrentRoute<Page> = router::current(cx);
        assert_eq!(route.route, Page::SwitchVariants, "a redirect lands on its target");
        assert_eq!(route.matched, [Page::Switch, Page::SwitchVariants]);
        assert!(route.is_active(Page::Switch) && route.is_exact_active(Page::SwitchVariants));
        assert!(!route.is_exact_active(Page::Switch));
        assert_eq!(route.title, Some("Switch"), "the nearest title along matched");
        router::push(Page::SwitchBehavior, cx);
        assert_eq!(router::current::<Page>(cx).title, Some("Behavior"));
    });
}

#[gpui::test]
fn the_initial_route_redirects(cx: &mut TestAppContext) {
    cx.update(|cx| {
        router::init(Page::Switch, cx);
        assert_eq!(router::current::<Page>(cx).route, Page::SwitchVariants);
    });
}

routes! {
    enum Other {
        elsewhere: {},
    }
}

#[gpui::test]
#[should_panic(expected = "router::init runs once per app")]
fn a_second_router_panics(cx: &mut TestAppContext) {
    cx.update(|cx| {
        router::init(Page::Home, cx);
        router::init(Other::Elsewhere, cx);
    });
}

#[gpui::test]
fn params(cx: &mut TestAppContext) {
    cx.update(|cx| {
        router::init(Page::Home, cx);
        router::push(Page::User { id: "7".into() }, cx);
        assert_eq!(router::current::<Page>(cx).route, Page::User { id: "7".into() });
        router::push(Page::User { id: "8".into() }, cx);
        assert_eq!(router::current::<Page>(cx).route, Page::User { id: "8".into() }, "other params are another place");
        router::back(cx);
        assert_eq!(router::current::<Page>(cx).route, Page::User { id: "7".into() });
        let route = router::current::<Page>(cx);
        assert!(route.is_exact_active(Page::User { id: "other".into() }), "active ignores params");
    });
}

struct View {
    renders: Rc<Cell<u32>>,
}

impl Render for View {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = router::current::<Page>(cx);
        self.renders.set(self.renders.get() + 1);
        div()
    }
}

#[gpui::test]
fn an_observing_view_renders_each_navigation(cx: &mut TestAppContext) {
    cx.update(|cx| router::init(Page::Home, cx));
    let renders = Rc::new(Cell::new(0));
    let counter = renders.clone();
    let (_view, cx) = cx.add_window_view(move |_, cx| {
        cx.observe(&router::router::<Page>(cx), |_, _, cx| cx.notify()).detach();
        View { renders: counter }
    });
    cx.run_until_parked();
    let before = renders.get();
    cx.update(|_, cx| router::push(Page::Button, cx));
    cx.run_until_parked();
    assert_eq!(renders.get(), before + 1);
    cx.update(|_, cx| router::push(Page::Button, cx));
    cx.run_until_parked();
    assert_eq!(renders.get(), before + 1, "going where the app already is changes nothing");
}

/// Each config `routes!` rejects, and each navigation the types reject, fails to compile.
#[test]
fn bad_routes_fail_to_compile() {
    crate::test_support::set_theme();
    trybuild::TestCases::new().compile_fail("src/router.ui/routes/*.rs");
}
