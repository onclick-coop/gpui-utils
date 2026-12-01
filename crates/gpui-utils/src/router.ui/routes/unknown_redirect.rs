// A redirect to a route that doesn't exist is a compile error.
use gpui_utils::routes;

routes! {
    enum Page {
        home: { redirect: dashboard },
    }
}

fn main() {}
