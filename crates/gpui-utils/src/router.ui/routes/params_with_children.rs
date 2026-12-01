// A route with params can't have children, since a child's parent has no params to fill in.
use gpui_utils::routes;

routes! {
    enum Page {
        user: { params: { id }, children: { profile: {} } },
    }
}

fn main() {}
