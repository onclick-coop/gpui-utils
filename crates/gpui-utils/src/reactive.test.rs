//! `use_ref` and `reactive` keep state across renders and render again on every change,
//! as Vue's `ref()` and `reactive()` do.

use gpui::{App, Context, IntoElement, Modifiers, Render, RenderOnce, TestAppContext, Window, div, prelude::*};
use gpui_utils::reactive::{reactive, use_ref};
use gpui_utils::tsx;

/// A counter whose count is a `ref`.
#[derive(IntoElement)]
struct Counter;

impl RenderOnce for Counter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = use_ref(window, cx, || 0);
        let label = format!("count-{}", count.get(cx));
        tsx! {
            <div data-testid="counter" class="size-8" onClick={move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| count.update(cx, |n| *n += 1)}>
                <div data-testid={label} class="size-4" />
            </div>
        }
    }
}

/// A form whose state is a `reactive` struct.
#[derive(Default)]
struct Form {
    clicks: u32,
    name: String,
}

#[derive(IntoElement)]
struct FormView;

impl RenderOnce for FormView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = reactive("form", window, cx, Form::default);
        let form = state.get(cx);
        let label = format!("form-{}-{}", form.clicks, form.name);
        tsx! {
            <div data-testid="form" class="size-8" onClick={move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| state.update(cx, |form| {
                form.clicks += 1;
                form.name.push('a');
            })}>
                <div data-testid={label} class="size-4" />
            </div>
        }
    }
}

struct Root;

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().gap_4().child(Counter).child(FormView)
    }
}

fn click(cx: &mut gpui::VisualTestContext, id: &'static str) {
    let center = cx.debug_bounds(id).expect(id).center();
    cx.simulate_click(center, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn a_ref_keeps_its_value_and_renders_on_change(cx: &mut TestAppContext) {
    let (_view, cx) = cx.add_window_view(|_, _| Root);
    cx.run_until_parked();
    assert!(cx.debug_bounds("count-0").is_some());
    click(cx, "counter");
    assert!(cx.debug_bounds("count-1").is_some(), "the click renders the new count");
    click(cx, "counter");
    assert!(cx.debug_bounds("count-2").is_some(), "the count survives renders");
}

#[gpui::test]
fn reactive_state_renders_when_any_field_changes(cx: &mut TestAppContext) {
    let (_view, cx) = cx.add_window_view(|_, _| Root);
    cx.run_until_parked();
    assert!(cx.debug_bounds("form-0-").is_some());
    click(cx, "form");
    assert!(cx.debug_bounds("form-1-a").is_some());
}

#[gpui::test]
fn observe_runs_after_each_change(cx: &mut TestAppContext) {
    use std::{cell::RefCell, rc::Rc};
    let seen = Rc::new(RefCell::new(Vec::new()));
    let entity = cx.new(|_| 0);
    let value = gpui_utils::reactive::Ref::from_entity(entity);
    let _watch = cx.update(|cx| {
        let seen = seen.clone();
        value.observe(cx, move |n, _| seen.borrow_mut().push(n))
    });
    cx.update(|cx| value.set(cx, 3));
    cx.update(|cx| value.update(cx, |n| *n += 1));
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), [3, 4]);
}
