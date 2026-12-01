// A misspelled param is a compile error.
use gpui_utils::{router, routes};

routes! {
    enum Page {
        home: {},
        user: { params: { id } },
    }
}

fn start(cx: &mut gpui::App) {
    router::init(Page::Home, cx);
    router::push(Page::User { idd: "7".into() }, cx);
}

fn main() {}
