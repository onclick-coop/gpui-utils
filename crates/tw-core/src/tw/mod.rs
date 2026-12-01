//! Parses a Tailwind class string into GPUI style calls, at compile time.
//!
//! Each class becomes method calls on a `Styled` value; a class with a state
//! prefix (`hover:`, `focus-visible:`, `hover-focus:`) joins that state's single
//! closure, and a breakpoint prefix (`sm:` to `2xl:`, `max-sm:` to `max-2xl:`)
//! applies its calls only when the window is at least (or under) that width.
//! A class this module doesn't know is an error that names it.

mod gradient;
mod layout;
mod parts;
mod shadow;
pub mod tokens;
mod utility;
mod value;
#[allow(unused_imports)]
use gradient::*;
#[allow(unused_imports)]
use layout::*;
pub use parts::parts_tokens;
#[allow(unused_imports)]
use shadow::*;
#[allow(unused_imports)]
use utility::*;
pub use value::color_value;
#[allow(unused_imports)]
use value::*;

use proc_macro2::TokenStream;
use quote::quote;

/// The style calls for one class string, grouped by when they apply.
#[derive(Default)]
pub struct Styles {
    pub base: Vec<TokenStream>,
    pub hover: Vec<TokenStream>,
    pub focus: Vec<TokenStream>,
    pub focus_visible: Vec<TokenStream>,
    /// The group this element names (`group`, `group/name`), for its children's `group-hover:`.
    /// GPUI gives an element one group, so a second name is rejected.
    pub group: Option<String>,
    /// Calls that apply while a named ancestor group is hovered (`group-hover:`, `group-hover/name:`).
    /// GPUI gives an element one group-hover style, so the classes merge, under one group name.
    pub group_hover: Option<(String, Vec<TokenStream>)>,
    /// Calls that apply from a breakpoint's width up (`min`) or below it (`max`).
    pub responsive: Vec<(Bound, f32, Vec<TokenStream>)>,
    /// Transition classes, which describe motion rather than a static style.
    pub transitions: Vec<String>,
    /// A linear gradient's direction, `from-*` color, and `to-*` color, assembled after parsing.
    gradient: Gradient,
    /// Each state's box shadows, assembled after parsing: the list (`shadow-sm`, `shadow-none`,
    /// `shadow-[...]`), a color that replaces each shadow's (`shadow-red-500`), and an alpha.
    shadows: Vec<(State, Layers)>,
}

/// One state's shadow layers, drawn in Tailwind's order: inset shadow, inset ring, ring
/// offset, ring, shadow.
#[derive(Clone, Default)]
struct Layers {
    inset_shadow: ShadowSpec,
    shadow: ShadowSpec,
    /// `inset-ring`: a width and color.
    inset_ring: (Option<f32>, Option<[f32; 4]>),
    /// `ring`: a width, a color, and whether `ring-inset` draws it inside.
    ring: (Option<f32>, Option<[f32; 4]>, bool),
    /// `ring-offset`: a width and color, white unless set.
    ring_offset: (Option<f32>, Option<[f32; 4]>),
}

#[derive(Clone, Default)]
struct ShadowSpec {
    list: Option<Vec<Shadow>>,
    color: Option<[f32; 4]>,
    alpha: Option<f32>,
}

#[derive(Clone, Copy)]
struct Shadow {
    x: f32,
    y: f32,
    blur: f32,
    spread: f32,
    color: [f32; 4],
    inset: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Bound {
    Min,
    Max,
}

#[derive(Default)]
struct Gradient {
    angle: Option<f32>,
    /// Interpolate in sRGB (`/srgb`) rather than Oklab, Tailwind's default.
    srgb: bool,
    /// The `from-N%` and `to-N%` stop positions, from 0 to 1.
    from_position: Option<f32>,
    to_position: Option<f32>,
    from: Option<[f32; 4]>,
    to: Option<[f32; 4]>,
    hover_from: Option<[f32; 4]>,
    hover_to: Option<[f32; 4]>,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Base,
    Hover,
    Focus,
    FocusVisible,
}

/// The font a class list sets, for `ch` lengths: its family, weight, and size, each the
/// page's own (`sans`, 400, 1rem, as Tailwind's preflight sets) unless a class in the list
/// names one. A font a parent sets can't be seen from here.
#[derive(Clone)]
struct ChFont {
    family: String,
    weight: String,
    size: Length,
}

thread_local! {
    static CH_FONT: std::cell::RefCell<Option<ChFont>> = const { std::cell::RefCell::new(None) };
}

fn ch_font(classes: &str) -> ChFont {
    let theme = tokens::theme();
    let mut font = ChFont { family: "sans".into(), weight: "400".into(), size: Length::Px(theme.rem) };
    // Base classes only: a font behind a variant doesn't hold at rest.
    for class in classes.split_whitespace().filter(|c| !c.contains(':')) {
        if let Some(name) = class.strip_prefix("font-") {
            if theme.fonts.contains_key(name) {
                font.family = name.to_owned();
            } else if let Some(weight) = theme.weights.get(name) {
                font.weight = format!("{weight}");
            }
        } else if let Some(name) = class.strip_prefix("text-") {
            let name = name.split('/').next().unwrap_or(name);
            if let Some(fluid) = theme.fluid_texts.get(name) {
                font.size = Length::Fluid(fluid.size);
            } else if let Some([size, _]) = theme.texts.get(name) {
                font.size = Length::Px(*size);
            }
        }
    }
    font
}

/// Parses every class in `classes`, or returns the classes it can't map.
pub fn parse(classes: &str) -> Result<Styles, Vec<String>> {
    CH_FONT.with(|cell| *cell.borrow_mut() = Some(ch_font(classes)));
    let mut styles = Styles::default();
    let mut unknown = Vec::new();
    for class in classes.split_whitespace() {
        if parse_class(class, &mut styles).is_none() {
            unknown.push(class.to_owned());
        }
    }
    finish_gradient(&mut styles);
    finish_shadows(&mut styles);
    if unknown.is_empty() { Ok(styles) } else { Err(unknown) }
}

fn parse_class(class: &str, styles: &mut Styles) -> Option<()> {
    let mut states = vec![State::Base];
    let mut responsive: Option<(Bound, f32)> = None;
    let mut group_hover: Option<String> = None;
    // `!` marks a class important, before or after it (`!flex`, `flex!`). GPUI has no
    // cascade for it to win, so it parses and has no effect.
    let class = class.strip_suffix('!').or_else(|| class.strip_prefix('!')).unwrap_or(class);
    if class.is_empty() || class.starts_with('!') || class.ends_with('!') {
        return None;
    }
    let mut rest = class;
    while let Some((prefix, tail)) = split_prefix(rest) {
        // Stacked variants must all hold at once, which GPUI can't express for two states or
        // a state with a breakpoint, so only one variant is accepted per class.
        if states != [State::Base] || responsive.is_some() || group_hover.is_some() {
            return None;
        }
        match prefix {
            "hover" => states = vec![State::Hover],
            "focus" => states = vec![State::Focus],
            // A named ancestor group's hover, through GPUI's groups: `group-hover:` or `group-hover/name:`.
            "group-hover" => group_hover = Some("group".to_owned()),
            _ if prefix.starts_with("group-hover/") => {
                let name = &prefix["group-hover/".len()..];
                if name.is_empty() {
                    return None;
                }
                group_hover = Some(name.to_owned());
            }
            "focus-visible" => states = vec![State::FocusVisible],
            // components' own variant: a keyboard-focused control looks as it does under the pointer.
            "hover-focus" => states = vec![State::Hover, State::FocusVisible],
            _ => {
                let (bound, name) = match prefix.strip_prefix("max-") {
                    Some(name) => (Bound::Max, name),
                    None => (Bound::Min, prefix),
                };
                // A theme breakpoint, or an arbitrary width: min-[640px]:, max-[40rem]:.
                let width = match tokens::theme().breakpoints.get(name) {
                    Some(width) => *width,
                    None if prefix.starts_with("min-") || prefix.starts_with("max-") => {
                        let inner = name.strip_prefix("min-").unwrap_or(name);
                        let inner = inner.strip_prefix('[')?.strip_suffix(']')?;
                        match inner.strip_suffix("em") {
                            Some(em) if !inner.ends_with("rem") => em.parse::<f32>().ok()? * 16.,
                            _ => css_px(inner)?,
                        }
                    }
                    None => return None,
                };
                responsive = Some((bound, width));
            }
        }
        rest = tail;
    }

    if is_transition(rest) {
        styles.transitions.push(class.to_owned());
        return Some(());
    }
    // `group` and `group/name` name this element as a group for its children's `group-hover:`.
    if rest == "group" || rest.starts_with("group/") {
        if states != [State::Base] || responsive.is_some() || group_hover.is_some() {
            return None;
        }
        let name = rest.strip_prefix("group/").unwrap_or("group");
        if name.is_empty() {
            return None;
        }
        match &styles.group {
            Some(existing) if existing != name => return None,
            _ => styles.group = Some(name.to_owned()),
        }
        return Some(());
    }
    // A group's hover takes plain style calls only; its gradient and shadows would need their own merge.
    if let Some(group) = group_hover {
        let calls = utility(rest)?;
        match &mut styles.group_hover {
            Some((existing, merged)) if *existing == group => merged.extend(calls),
            Some(_) => return None,
            None => styles.group_hover = Some((group, calls)),
        }
        return Some(());
    }
    if let Some(()) = gradient_stop(rest, &states, &mut styles.gradient) {
        return Some(());
    }
    if responsive.is_none() && shadow_class(rest, &states, &mut styles.shadows).is_some() {
        return Some(());
    }
    let calls = utility(rest)?;
    if let Some((bound, width)) = responsive {
        styles.responsive.push((bound, width, calls));
        return Some(());
    }
    for state in states {
        match state {
            State::Base => styles.base.extend(calls.iter().cloned()),
            State::Hover => styles.hover.extend(calls.iter().cloned()),
            State::Focus => styles.focus.extend(calls.iter().cloned()),
            State::FocusVisible => styles.focus_visible.extend(calls.iter().cloned()),
        }
    }
    Some(())
}

/// Splits off the first `prefix:`, skipping colons inside an arbitrary value's parentheses.
fn split_prefix(class: &str) -> Option<(&str, &str)> {
    let mut depth = 0;
    for (index, c) in class.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ':' if depth == 0 => return Some((&class[..index], &class[index + 1..])),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
#[path = "mod.test.rs"]
mod tests;
