//! class-variance-authority 0.7.1 as a typed macro. `cva!` generates a module per
//! config with variant enums, a `Props` struct, and `classes()`; with `#[tailwind]` it
//! also styles elements through `tw!`'s parser. This module holds `cx` and the `Prop`
//! type the generated props use.

pub use gpui_utils_macros::cva;

/// One variant prop. `Unset` is `undefined`, so the variant's default applies;
/// `Null` is `null`, which turns the variant off even when it has a default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Prop<T> {
    #[default]
    Unset,
    Null,
    Is(T),
}

impl<T> From<T> for Prop<T> {
    fn from(value: T) -> Self {
        Prop::Is(value)
    }
}

/// A class value as `cx` (clsx) accepts it: nothing, one class, or a nested list.
#[derive(Clone, Debug, PartialEq)]
pub enum ClassValue {
    /// `null`, `undefined`, `false`, `0`, an empty string, or an object of only false conditions.
    None,
    One(&'static str),
    Many(Vec<ClassValue>),
}

impl From<&'static str> for ClassValue {
    fn from(class: &'static str) -> Self {
        if class.is_empty() { ClassValue::None } else { ClassValue::One(class) }
    }
}

impl<const N: usize> From<[ClassValue; N]> for ClassValue {
    fn from(values: [ClassValue; N]) -> Self {
        ClassValue::Many(values.into())
    }
}

/// Joins class values with spaces, skipping empty ones and flattening nested lists, as clsx does.
pub fn cx(values: &[ClassValue]) -> String {
    let mut out = Vec::new();
    for value in values {
        flatten(value, &mut out);
    }
    out.join(" ")
}

fn flatten(value: &ClassValue, out: &mut Vec<&'static str>) {
    match value {
        ClassValue::None => {}
        ClassValue::One(class) => out.push(class),
        ClassValue::Many(values) => values.iter().for_each(|value| flatten(value, out)),
    }
}

/// What `class={...}` in `tsx!` takes: anything that styles an element, such as a closure
/// `|el| button_variants::apply(el, &props)`.
pub trait Applier<E> {
    fn apply(self, element: E) -> E;
}

impl<E, F: FnOnce(E) -> E> Applier<E> for F {
    fn apply(self, element: E) -> E {
        self(element)
    }
}

#[cfg(test)]
#[path = "cva.test.rs"]
mod tests;
#[cfg(test)]
#[path = "cva.upstream.test.rs"]
mod upstream_tests;
