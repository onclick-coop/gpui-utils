// Redirects that loop are a compile error.
use gpui_utils::routes;

routes! {
    enum Page {
        a: { redirect: b },
        b: { redirect: c },
        c: { redirect: a },
    }
}

fn main() {}
