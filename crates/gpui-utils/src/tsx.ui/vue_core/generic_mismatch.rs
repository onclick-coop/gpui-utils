use gpui::{IntoElement, ParentElement};
use gpui_utils::{Props, tsx};

#[derive(Props)]
pub struct FooProps {
    pub foo: i32,
}

#[allow(non_snake_case)]
pub fn Foo(props: FooProps) -> impl IntoElement {
    gpui::div().child(props.foo.to_string())
}

#[derive(Props)]
pub struct CompProps<T: 'static> {
    pub msg: T,
    pub list: Vec<T>,
}

#[allow(non_snake_case)]
pub fn Comp<T: 'static>(props: CompProps<T>) -> impl IntoElement {
    let _ = (props.msg, props.list);
    gpui::div()
}

// defineComponent generic: msg and list disagree on T.
fn main() {
    let _ = tsx! { <Comp msg="fse" list={vec![123]} /> };
}
