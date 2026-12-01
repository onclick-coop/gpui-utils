//! Tailwind classes as typed GPUI styles.
//!
//! `tw!(div(), "flex items-center gap-3")` applies classes at compile time, with values
//! from the calling crate's `tw.theme.json`; an unknown class is a compile error. This
//! module is what the expansions call at runtime: the window width for breakpoint and
//! fluid classes, and style helpers for utilities GPUI has no method for.

use gpui::{BoxShadow, Hsla, Pixels, Rgba, Styled, point, px};
use std::cell::Cell;

thread_local! {
    static VIEWPORT_WIDTH: Cell<f32> = const { Cell::new(f32::MAX) };
}

/// The window width breakpoint classes compare against, in px.
pub fn viewport_width() -> f32 {
    VIEWPORT_WIDTH.with(Cell::get)
}

/// Records the window width; the root view calls this at the start of each render.
pub fn set_viewport_width(width: Pixels) {
    VIEWPORT_WIDTH.with(|cell| cell.set(f32::from(width)));
}

/// The box shadow slot a halo (`drama-*`) uses; the focus outline uses the next one.
const DRAMA: usize = 0;
const OUTLINE: usize = 1;

fn shadow_slot<S: Styled>(styled: &mut S, slot: usize) -> &mut BoxShadow {
    let shadows = styled.style().box_shadow.get_or_insert_with(Vec::new);
    while shadows.len() <= slot {
        shadows.push(BoxShadow {
            color: Hsla::transparent_black(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: false,
        });
    }
    &mut shadows[slot]
}

/// Styles for utilities that GPUI has no method for.
pub trait TwExt: Styled + Sized {
    /// `aspect-auto`: no aspect ratio, so the element sizes from its content and constraints.
    fn tw_aspect_auto(mut self) -> Self {
        self.style().aspect_ratio = None;
        self
    }

    /// `drama-N`: a halo with no offset, blurred over N spacing steps.
    fn drama_spread(mut self, blur: f32) -> Self {
        shadow_slot(&mut self, DRAMA).blur_radius = px(blur);
        self
    }

    /// `drama-<color>`: the halo's color.
    fn drama_color(mut self, color: Rgba) -> Self {
        shadow_slot(&mut self, DRAMA).color = color.into();
        self
    }

    /// `outline-N`: the focus outline's width, drawn as a solid ring.
    fn outline_width(mut self, width: f32) -> Self {
        let ring = shadow_slot(&mut self, OUTLINE);
        ring.spread_radius = px(width) + ring.spread_radius;
        self
    }

    /// `outline-offset-N`: how far the ring sits outside the element. A box shadow
    /// can't leave the gap transparent, so the ring grows by the offset instead.
    /// A negative offset (`-outline-offset-N`) draws the ring inside the element.
    fn outline_offset(mut self, offset: f32) -> Self {
        let ring = shadow_slot(&mut self, OUTLINE);
        if offset < 0. {
            ring.inset = true;
        } else {
            ring.spread_radius = px(offset) + ring.spread_radius;
        }
        self
    }

    /// `outline-<color>`: the ring's color.
    fn outline_color(mut self, color: Rgba) -> Self {
        shadow_slot(&mut self, OUTLINE).color = color.into();
        self
    }
}

impl<S: Styled> TwExt for S {}

/// Setters for style fields GPUI's `Styled` has no method for on every element.
pub trait TwFields: Styled + Sized {
    /// `overflow-hidden`, `overflow-x-visible`, `overflow-clip`, and the rest: sets the chosen axes.
    fn tw_overflow(mut self, x: bool, y: bool, overflow: gpui::Overflow) -> Self {
        if x {
            self.style().overflow.x = Some(overflow);
        }
        if y {
            self.style().overflow.y = Some(overflow);
        }
        self
    }

    /// `place-content-stretch`'s justify half; GPUI has no `justify_stretch` method.
    fn tw_justify_stretch(mut self) -> Self {
        self.style().justify_content = Some(gpui::JustifyContent::Stretch);
        self
    }

    /// `justify-normal`: no justify-content of its own.
    fn tw_justify_normal(mut self) -> Self {
        self.style().justify_content = None;
        self
    }

    /// `self-auto`: the element takes its parent's alignment.
    fn tw_self_auto(mut self) -> Self {
        self.style().align_self = None;
        self
    }

    /// `line-clamp-none`: no line limit.
    fn tw_line_clamp_none(mut self) -> Self {
        self.text_style().line_clamp = None;
        self
    }

    /// `bg-none`: no background image (gradient) and no fill.
    fn tw_bg_none(mut self) -> Self {
        self.style().background = None;
        self
    }

    /// `shadow-*`: the element's shadows, after the halo's and outline's slots.
    fn tw_shadows(mut self, shadows: Vec<BoxShadow>) -> Self {
        let list = self.style().box_shadow.get_or_insert_with(Vec::new);
        // Keep the halo (slot 0) and outline (slot 1), filling them in if unset.
        while list.len() < 2 {
            list.push(BoxShadow {
                color: Hsla::transparent_black(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(0.),
                inset: false,
            });
        }
        list.truncate(2);
        list.extend(shadows);
        self
    }

    /// `visible`.
    fn tw_visible(mut self) -> Self {
        self.style().visibility = Some(gpui::Visibility::Visible);
        self
    }

    /// `invisible`: laid out but not drawn.
    fn tw_invisible(mut self) -> Self {
        self.style().visibility = Some(gpui::Visibility::Hidden);
        self
    }
}

impl<S: Styled> TwFields for S {}

/// A fluid value in px: from `from` at viewport width `from_width` to `to` at `to_width`,
/// held flat outside them, as a CSS `clamp()` with rem and vw terms rounded to four
/// decimals computes it. Before the first render records a width, `default_width` stands in.
pub fn fluid_px(from: f32, to: f32, from_width: f32, to_width: f32, default_width: f32) -> Pixels {
    let width = viewport_width();
    let width = if width == f32::MAX { default_width } else { width };
    px(fluid_at(from, to, from_width, to_width, width))
}

/// [`fluid_px`] at a given viewport width.
pub fn fluid_at(from: f32, to: f32, from_width: f32, to_width: f32, viewport: f32) -> f32 {
    const ROOT_PX: f32 = 16.;
    let round4 = |value: f32| (value * 10_000.).round() / 10_000.;
    let slope = (to - from) / (to_width - from_width);
    let intercept_rem = round4((from - slope * from_width) / ROOT_PX);
    let vw = round4(slope * 100.);
    let value = intercept_rem * ROOT_PX + vw * viewport / 100.;
    let min = round4(from.min(to) / ROOT_PX) * ROOT_PX;
    let max = round4(from.max(to) / ROOT_PX) * ROOT_PX;
    value.clamp(min, max)
}

/// A class string with its compiled styles, from `tw_class!("...")`: what a `#[tailwind]`
/// `cva!` config's `class` and `class_name` props take, so a class passed in props is checked
/// at compile time and styles the element, as one in the config does.
#[derive(Clone, Copy)]
pub struct TwClass {
    pub text: &'static str,
    pub parts: TwParts,
}

/// Classes compare and print by their text: the same text compiles to the same styles.
impl PartialEq for TwClass {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl std::fmt::Debug for TwClass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "tw_class!({:?})", self.text)
    }
}

/// One class string's styles, split by when they apply, as `cva!`'s `#[tailwind]` mode
/// compiles them: base styles, hover, focus and focus-visible styles, and breakpoint styles.
#[derive(Clone, Copy)]
pub struct TwParts {
    pub base: fn(gpui::StyleRefinement) -> gpui::StyleRefinement,
    pub hover: Option<fn(gpui::StyleRefinement) -> gpui::StyleRefinement>,
    pub focus: Option<fn(gpui::StyleRefinement) -> gpui::StyleRefinement>,
    pub focus_visible: Option<fn(gpui::StyleRefinement) -> gpui::StyleRefinement>,
    pub responsive: fn(gpui::StyleRefinement) -> gpui::StyleRefinement,
}

/// Clears a base outline ring that has no width, which GPUI would otherwise paint as a fill
/// under the element, and returns its color for the states that give it a width.
fn settle_outline(base: &mut gpui::StyleRefinement) -> Option<Hsla> {
    let ring = base.box_shadow.as_mut()?.get_mut(OUTLINE)?;
    let color = (ring.color.a > 0.).then_some(ring.color);
    if ring.spread_radius <= px(0.) {
        ring.color = Hsla::transparent_black();
    }
    color
}

/// Applies several class strings' parts to an element in order, so later classes win,
/// merging their hover, focus and focus-visible styles into the single call GPUI allows each.
pub fn apply_parts<E: gpui::InteractiveElement + Styled>(mut element: E, parts: impl IntoIterator<Item = TwParts>) -> E {
    use gpui::Refineable as _;
    let mut base = gpui::StyleRefinement::default();
    let mut hover: Option<gpui::StyleRefinement> = None;
    let mut focus: Option<gpui::StyleRefinement> = None;
    let mut focus_visible: Option<gpui::StyleRefinement> = None;
    for part in parts {
        base = (part.responsive)((part.base)(base));
        if let Some(f) = part.hover {
            hover = Some(f(hover.unwrap_or_default()));
        }
        if let Some(f) = part.focus {
            focus = Some(f(focus.unwrap_or_default()));
        }
        if let Some(f) = part.focus_visible {
            focus_visible = Some(f(focus_visible.unwrap_or_default()));
        }
    }
    // An outline is a ring only once it has a width. Its color can come from a class with
    // no width (`outline-primary`), which in CSS draws nothing, and its width from a state
    // (`focus-visible:outline-2`), which then draws in that color.
    let color = settle_outline(&mut base);
    for state in [hover.as_mut(), focus.as_mut(), focus_visible.as_mut()].into_iter().flatten() {
        if let Some(ring) = state.box_shadow.as_mut().and_then(|shadows| shadows.get_mut(OUTLINE))
            && ring.spread_radius > px(0.)
            && ring.color.a == 0.
            && let Some(color) = color
        {
            ring.color = color;
        }
    }
    element.style().refine(&base);
    if let Some(hover) = hover {
        element = element.hover(move |s| s.refined(hover));
    }
    if let Some(focus) = focus {
        element = element.focus(move |s| s.refined(focus));
    }
    if let Some(focus_visible) = focus_visible {
        element = element.focus_visible(move |s| s.refined(focus_visible));
    }
    element
}

/// A theme color's sRGB channels and alpha, from 0 to 1, as `tw_color!` resolves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl TwColor {
    pub fn hsla(self) -> gpui::Hsla {
        gpui::Rgba { r: self.r, g: self.g, b: self.b, a: self.a }.into()
    }
}

#[cfg(test)]
#[path = "tw.upstream.test.rs"]
mod upstream_tests;

#[cfg(test)]
#[path = "tw.test.rs"]
mod tests;
