// A route name used twice is a compile error, where Vue Router would let the last one win.
use gpui_utils::routes;

routes! {
    enum Page {
        home: {},
        settings: { children: { home: {} } },
    }
}

fn main() {}
