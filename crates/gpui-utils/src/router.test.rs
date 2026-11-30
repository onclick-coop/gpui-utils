//! The router's records, history, and resolved routes, after Vue Router's own behavior.

use gpui::{Context, IntoElement, Render, TestAppContext, Window, div};
use gpui_utils::router::{self, NoMatch, RouteLocation, RouteRecord};
use std::cell::Cell;
use std::rc::Rc;

fn routes() -> Vec<RouteRecord> {
    vec![
        RouteRecord::new("home").title("Showcase"),
        RouteRecord::new("switch")
            .title("Switch")
            .redirect("switch-variants")
            .children(vec![RouteRecord::new("switch-variants"), RouteRecord::new("switch-behavior").title("Behavior")]),
        RouteRecord::new("button").title("Button"),
        RouteRecord::new("user").title("User"),
        RouteRecord::new("loop-a").redirect("loop-b"),
        RouteRecord::new("loop-b").redirect("loop-a"),
    ]
}

#[gpui::test]
fn push_back_forward_and_replace(cx: &mut TestAppContext) {
    cx.update(|cx| {
        router::init(routes(), "home", cx).unwrap();
        router::push("button", cx).unwrap();
        router::push("user", cx).unwrap();
        assert_eq!(router::current(cx).name, "user");
        router::back(cx);
        assert_eq!(router::current(cx).name, "button");
        router::forward(cx);
        assert_eq!(router::current(cx).name, "user");
        router::back(cx);
        router::push("home", cx).unwrap();
        router::forward(cx);
        assert_eq!(router::current(cx).name, "home", "a push drops the forward entries");
        router::replace("user", cx).unwrap();
        router::back(cx);
        assert_eq!(router::current(cx).name, "button", "replace doesn't add an entry");
        router::back(cx);
        router::back(cx);
        assert_eq!(router::current(cx).name, "home", "back stops at the first entry");
        assert!(!router::router(cx).read(cx).can_go_back());
    });
}

#[gpui::test]
fn redirects_children_matched_and_titles(cx: &mut TestAppContext) {
    cx.update(|cx| {
        router::init(routes(), "home", cx).unwrap();
        router::push("switch", cx).unwrap();
        let route = router::current(cx);
        assert_eq!(route.name, "switch-variants", "a redirect lands on its target");
        assert_eq!(route.matched, ["switch", "switch-variants"]);
        assert!(route.is_active("switch") && route.is_exact_active("switch-variants"));
        assert!(!route.is_exact_active("switch"));
        assert_eq!(route.title.as_deref(), Some("Switch"), "the nearest title along matched");
        router::push("switch-behavior", cx).unwrap();
        assert_eq!(router::current(cx).title.as_deref(), Some("Behavior"));
    });
}

#[gpui::test]
fn params_unknown_names_and_redirect_loops(cx: &mut TestAppContext) {
    cx.update(|cx| {
        router::init(routes(), "home", cx).unwrap();
        router::push(RouteLocation::new("user").param("id", "7"), cx).unwrap();
        assert_eq!(router::current(cx).params.get("id").map(|v| v.as_ref()), Some("7"));
        router::push(RouteLocation::new("user").param("id", "8"), cx).unwrap();
        assert_eq!(router::current(cx).params.get("id").map(|v| v.as_ref()), Some("8"), "other params are another place");
        assert_eq!(router::push("nowhere", cx), Err(NoMatch("nowhere".into())));
        assert_eq!(router::current(cx).params.get("id").map(|v| v.as_ref()), Some("8"), "a failed push stays put");
        assert!(router::push("loop-a", cx).is_err(), "a redirect loop is no match");
        assert!(router::router(cx).read(cx).has_route("button"));
    });
    assert!(cx.update(|cx| router::init(routes(), "nowhere", cx)).is_err());
}

struct Page {
    renders: Rc<Cell<u32>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = router::current(cx);
        self.renders.set(self.renders.get() + 1);
        div()
    }
}

#[gpui::test]
fn an_observing_view_renders_each_navigation(cx: &mut TestAppContext) {
    cx.update(|cx| router::init(routes(), "home", cx).unwrap());
    let renders = Rc::new(Cell::new(0));
    let counter = renders.clone();
    let (_view, cx) = cx.add_window_view(move |_, cx| {
        cx.observe(&router::router(cx), |_, _, cx| cx.notify()).detach();
        Page { renders: counter }
    });
    cx.run_until_parked();
    let before = renders.get();
    cx.update(|_, cx| router::push("button", cx).unwrap());
    cx.run_until_parked();
    assert_eq!(renders.get(), before + 1);
    cx.update(|_, cx| router::push("button", cx).unwrap());
    cx.run_until_parked();
    assert_eq!(renders.get(), before + 1, "going where the app already is changes nothing");
}
