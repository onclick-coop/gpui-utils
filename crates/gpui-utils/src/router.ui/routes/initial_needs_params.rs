// Starting at a route with params, without giving them, doesn't compile.
use gpui_utils::{router, routes};

routes! {
    enum Page {
        user: { params: { id } },
    }
}

fn start(cx: &mut gpui::App) {
    router::init(Page::User, cx);
}

fn main() {}
