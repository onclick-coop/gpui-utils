use gpui_utils::tsx;

// `data-*` values are type-checked though dropped, so an undefined name fails to compile;
// a value that would panic is never run.
fn main() {
    let _ = tsx! { <div data-x={this_name_does_not_exist} data-y={panic!()} /> };
}
