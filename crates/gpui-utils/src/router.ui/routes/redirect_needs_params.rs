// A redirect to a route with params is a compile error, since a redirect can't fill them in.
use gpui_utils::routes;

routes! {
    enum Page {
        home: { redirect: user },
        user: { params: { id } },
    }
}

fn main() {}
