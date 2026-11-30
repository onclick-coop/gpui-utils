use gpui::{IntoElement, SharedString};
use gpui_utils::{Props, tsx};

#[derive(Props)]
pub struct Test1Props {
    #[prop(default)]
    pub x: Option<i32>,
    #[prop(default, into)]
    pub s: Option<SharedString>,
}
#[allow(non_snake_case)]
pub fn Test1(props: Test1Props) -> impl IntoElement {
    let _ = (props.x, props.s);
    gpui::div()
}

#[derive(Props)]
pub struct Test2Props {
    #[prop(into)]
    pub reqd: SharedString,
}
#[allow(non_snake_case)]
pub fn Test2(props: Test2Props) -> impl IntoElement {
    let _ = props.reqd;
    gpui::div()
}

#[derive(Props)]
pub struct CallbackProps {
    pub c1: Box<dyn Fn(&str) -> usize>,
}
#[allow(non_snake_case)]
pub fn Callback(props: CallbackProps) -> impl IntoElement {
    let _ = props.c1;
    gpui::div()
}

#[derive(Props)]
pub struct OtherProps {
    pub y: i32,
}

#[derive(Props)]
pub struct InferParamProps<T: 'static> {
    pub values: Vec<T>,
    pub select_handler: Box<dyn Fn(T)>,
}
#[allow(non_snake_case)]
pub fn InferParam<T: 'static>(props: InferParamProps<T>) -> impl IntoElement {
    let _ = props.values;
    gpui::div()
}

#[derive(Props)]
pub struct FnumProps {}
#[allow(non_snake_case)]
pub fn Fnum(_props: FnumProps) -> i32 {
    42
}

fn take(_: impl IntoElement) {}

fn main() {
    take(tsx! { <InferParam values={vec![1, 2]} selectHandler={|val: &str| { let _ = val; }} /> });
}
