use gpui_utils::tsx;
// TypeScript rejects a repeated attribute (TS17001).

fn main() {
    let _ = tsx! { <div id="a" id="b" /> };
}
