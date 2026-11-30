//! Vue's `ref()` and `reactive()` over GPUI's keyed element state.
//!
//! ```ignore
//! fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
//!     let count = use_ref(window, cx, || 0);
//!     tsx! { <button data-testid="inc" onClick={move |_, _, cx| count.update(cx, |n| *n += 1)}>{count.get(cx).to_string()}</button> }
//! }
//! ```
//!
//! A [`Ref`] lives as long as the element that created it keeps rendering, as a component's
//! `setup()` state does. Every [`Ref::set`] and [`Ref::update`] notifies, so the view that
//! created it renders again, as assigning to a Vue ref does; there is no way to change the
//! value without notifying, which GPUI's own entities allow and which renders nothing.
//!
//! What maps and what doesn't:
//! - `ref(x)` is [`use_ref`] (or [`use_keyed_ref`] inside a list), and `reactive({...})` is
//!   [`reactive`] over a struct: GPUI tracks the whole value, not each field, so changing
//!   any field renders the view again.
//! - `ref.value` is [`Ref::get`] to read and [`Ref::set`] or [`Ref::update`] to write.
//! - `computed()` is plain code in `render`, which runs on every change.
//! - `watch()` is [`Ref::observe`], over GPUI's `observe`.
//! - Vue's deep proxies and automatic dependency tracking have no counterpart: a `Ref` is
//!   read and written through `cx`, explicitly.

use gpui::{App, ElementId, Entity, Subscription, Window};

/// A value that renders its view again whenever it changes, as Vue's `ref()`.
pub struct Ref<T: 'static> {
    entity: Entity<T>,
}

impl<T: 'static> Clone for Ref<T> {
    fn clone(&self) -> Self {
        Self { entity: self.entity.clone() }
    }
}

impl<T: 'static> Ref<T> {
    /// Wraps an existing entity, so state a view already owns reads and writes the same way.
    pub fn from_entity(entity: Entity<T>) -> Self {
        Self { entity }
    }

    /// The value, as `ref.value` reads it.
    pub fn get<'a>(&self, cx: &'a App) -> &'a T {
        self.entity.read(cx)
    }

    /// Replaces the value and renders the view again, as `ref.value = x`.
    pub fn set(&self, cx: &mut App, value: T) {
        self.entity.update(cx, |state, cx| {
            *state = value;
            cx.notify();
        });
    }

    /// Changes the value in place and renders the view again, as `state.count++` on a
    /// `reactive()` object.
    pub fn update<R>(&self, cx: &mut App, f: impl FnOnce(&mut T) -> R) -> R {
        self.entity.update(cx, |state, cx| {
            let result = f(state);
            cx.notify();
            result
        })
    }

    /// The entity underneath, for GPUI APIs that take one.
    pub fn entity(&self) -> &Entity<T> {
        &self.entity
    }
}

impl<T: Clone + 'static> Ref<T> {
    /// A copy of the value.
    pub fn value(&self, cx: &App) -> T {
        self.entity.read(cx).clone()
    }

    /// Calls `f` with a copy of the new value after each change, as `watch(ref, f)`; the
    /// watch ends when the returned subscription drops.
    pub fn observe(&self, cx: &mut App, mut f: impl FnMut(T, &mut App) + 'static) -> Subscription {
        cx.observe(&self.entity, move |entity, cx| {
            let value = entity.read(cx).clone();
            f(value, cx)
        })
    }
}

/// `ref(init())`, kept across renders by where it's called; inside a loop, use
/// [`use_keyed_ref`] with each item's key.
#[track_caller]
pub fn use_ref<T: 'static>(window: &mut Window, cx: &mut App, init: impl FnOnce() -> T) -> Ref<T> {
    let entity = window.use_state(cx, |_, _| init());
    Ref { entity }
}

/// `ref(init())`, kept across renders by `key`.
pub fn use_keyed_ref<T: 'static>(key: impl Into<ElementId>, window: &mut Window, cx: &mut App, init: impl FnOnce() -> T) -> Ref<T> {
    let entity = window.use_keyed_state(key, cx, |_, _| init());
    Ref { entity }
}

/// `reactive(init())`: a struct of state, kept across renders by `key`. Changing any field
/// through [`Ref::update`] renders the view again.
pub fn reactive<T: 'static>(key: impl Into<ElementId>, window: &mut Window, cx: &mut App, init: impl FnOnce() -> T) -> Ref<T> {
    use_keyed_ref(key, window, cx, init)
}

#[cfg(test)]
#[path = "reactive.test.rs"]
mod tests;
