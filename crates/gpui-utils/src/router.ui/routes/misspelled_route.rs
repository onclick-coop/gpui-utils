// Navigating to a route that doesn't exist is a compile error.
use gpui_utils::{router, routes};

routes! {
    enum Page {
        home: {},
        settings: {},
    }
}

fn start(cx: &mut gpui::App) {
    router::init(Page::Home, cx);
    router::push(Page::Setings, cx);
}

fn main() {}
