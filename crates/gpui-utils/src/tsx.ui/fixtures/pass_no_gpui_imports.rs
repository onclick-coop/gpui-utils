// Only `tsx!` is imported: no gpui prelude, no traits.
use gpui_utils::tsx;

fn view() -> impl gpui_utils::gpui::IntoElement {
    let items = ["a", "b"];
    tsx! {
        <div id="root" class="flex flex-col gap-4 hover:bg-red-500" role="group" aria-label="root" onClick={|_, _, _| {}}>
            <span data-testid="t" aria-selected={true} aria-expanded={false} aria-checked={true}>text &amp; more</span>
            <svg path="x.svg" class="w-4 h-4" />
            {..items.iter().map(|i| tsx! { <li data-testid={*i} /> })}
            <div gpui:flex gpui:w={gpui_utils::gpui::px(3.)} class={|el: gpui_utils::gpui::Div| el} />
            <>
                <p>fragment</p>
            </>
        </div>
    }
}

fn main() {
    let _ = view;
}
