// A route's params must all be given.
use gpui_utils::{router, routes};

routes! {
    enum Page {
        home: {},
        user: { params: { id, tab } },
    }
}

fn start(cx: &mut gpui::App) {
    router::init(Page::Home, cx);
    router::push(Page::User { id: "7".into() }, cx);
}

fn main() {}
