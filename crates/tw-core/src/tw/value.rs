//! The values every class reads: Tailwind numbers, spacing, lengths, CSS colors, alpha
//! modifiers, theme variables, and fluid sizes.

#[allow(unused_imports)]
use super::*;

/// `N` ch in the class list's font, which scales with a fluid text size.
pub(crate) fn ch_length(count: f32) -> Option<Length> {
    let font = CH_FONT.with(|cell| cell.borrow().clone())?;
    let ratio = *tokens::theme().ch.get(&font.family)?.get(&font.weight)?;
    match font.size {
        Length::Px(size) => Some(Length::Px(count * ratio * size)),
        Length::Fluid([from, to, from_width, to_width]) => {
            Some(Length::Fluid([from * count * ratio, to * count * ratio, from_width, to_width]))
        }
        _ => None,
    }
}

/// A number as Tailwind accepts it in a class: non-negative, a multiple of 0.25, with no
/// leading dot and no trailing zeros after the point (`2.5`, not `2.50`, `.75`, or `0.375`).
pub(crate) fn number(value: &str) -> Option<f32> {
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if value.contains('.') && (fraction.is_empty() || !fraction.bytes().all(|b| b.is_ascii_digit()) || fraction.ends_with('0')) {
        return None;
    }
    let number = value.parse::<f32>().ok()?;
    ((number * 4.).fract() == 0.).then_some(number)
}

/// Splits `text-(length:--heading-nav-size)` into ("text", "heading-nav-size").
pub(crate) fn arbitrary_var(class: &str) -> Option<(&str, &str)> {
    let (utility, rest) = class.split_once("-(")?;
    let inner = rest.strip_suffix(')')?;
    let var = inner.rsplit_once(':').map_or(inner, |(_, var)| var).strip_prefix("--")?;
    Some((utility, var))
}

/// A theme variable's raw value.
pub(crate) fn var_value(name: &str) -> Option<&'static str> {
    tokens::theme().vars.get(name).map(String::as_str)
}

/// A CSS length (rem or px) in px.
pub(crate) fn css_px(value: &str) -> Option<f32> {
    if let Some(rem) = value.strip_suffix("rem") {
        return rem.parse::<f32>().ok().map(|rem| rem * 16.);
    }
    value.strip_suffix("px")?.parse().ok()
}

/// A unitless number, including calc(a / b).
pub(crate) fn css_number(value: &str) -> Option<f32> {
    if let Some(inner) = value.strip_prefix("calc(").and_then(|v| v.strip_suffix(')')) {
        let (a, b) = inner.split_once('/')?;
        return Some(a.trim().parse::<f32>().ok()? / b.trim().parse::<f32>().ok()?);
    }
    value.parse().ok()
}

/// A fluid value at the current window width, as a CSS clamp() between two widths computes it.
pub(crate) fn fluid_px(fluid: &tokens::Fluid) -> TokenStream {
    let [from, to, from_width, to_width] = *fluid;
    let default_width = tokens::theme().default_width;
    quote!(::gpui_utils::tw::fluid_px(#from, #to, #from_width, #to_width, #default_width))
}

pub(crate) fn rgba(color: [f32; 4]) -> TokenStream {
    let [r, g, b, a] = color;
    quote!(::gpui_utils::gpui::Rgba { r: #r, g: #g, b: #b, a: #a })
}

/// A color with an optional alpha: a theme color, `transparent`, `white`, `black`, or an
/// arbitrary hex color (`[#0088cc]`), then `/50` (percent, as Tailwind's number rule allows),
/// `/[0.5]`, or `/[50%]`.
pub fn color_value(spec: &str) -> Option<[f32; 4]> {
    let (name, alpha) = match split_modifier(spec) {
        Some((name, modifier)) => (name, alpha_value(modifier)?),
        None => (spec, 1.),
    };
    let mut color = match name {
        "transparent" => [0., 0., 0., 0.],
        "white" => [1., 1., 1., 1.],
        "black" => [0., 0., 0., 1.],
        _ => match tokens::theme().colors.get(name) {
            Some(color) => *color,
            None => hex_color(name.strip_prefix('[')?.strip_suffix(']')?)?,
        },
    };
    color[3] *= alpha;
    Some(color)
}

/// Splits `name/modifier` at the last `/` outside brackets, as `red-500/[50%]`.
pub(crate) fn split_modifier(spec: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    let mut split = None;
    for (i, ch) in spec.char_indices() {
        match ch {
            '[' | '(' => depth += 1,
            ']' | ')' => depth -= 1,
            '/' if depth == 0 => split = Some(i),
            _ => {}
        }
    }
    split.map(|i| (&spec[..i], &spec[i + 1..]))
}

/// An alpha modifier: `50` and `2.25` are percentages, `[0.5]` a fraction, `[50%]` a percentage.
pub(crate) fn alpha_value(value: &str) -> Option<f32> {
    if let Some(inner) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
        if let Some(percent) = inner.strip_suffix('%') {
            return Some(percent.parse::<f32>().ok()? / 100.);
        }
        return inner.parse::<f32>().ok().filter(|a| (0.0..=1.0).contains(a));
    }
    number(value).map(|percent| percent / 100.)
}

/// `#rgb`, `#rgba`, `#rrggbb`, or `#rrggbbaa` as channels from 0 to 1.
pub(crate) fn hex_color(value: &str) -> Option<[f32; 4]> {
    let digits = value.strip_prefix('#')?;
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let expanded: String = match digits.len() {
        3 | 4 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => digits.to_owned(),
        _ => return None,
    };
    let byte = |i: usize| u8::from_str_radix(&expanded[i..i + 2], 16).ok().map(|b| b as f32 / 255.);
    Some([byte(0)?, byte(2)?, byte(4)?, if expanded.len() == 8 { byte(6)? } else { 1. }])
}

/// A spacing value: a theme spacing (`--spacing-4` wins over the multiplier, as in
/// Tailwind), a fluid spacing, a multiple of the spacing step, a fraction (`3/4`), an
/// arbitrary length (`[4px]`, `[1.5rem]`, `[50%]`), `px`, or a keyword.
pub(crate) fn spacing(value: &str) -> Option<Length> {
    match value {
        "px" => Some(Length::Px(1.)),
        "full" => Some(Length::Fraction(1.)),
        "auto" => Some(Length::Auto),
        _ => {
            if let Some(px) = tokens::theme().spacings.get(value) {
                return Some(Length::Px(*px));
            }
            if let Some(fluid) = tokens::theme().fluid_spacings.get(value) {
                return Some(Length::Fluid(*fluid));
            }
            if let Some(steps) = number(value) {
                return Some(Length::Px(steps * tokens::theme().spacing?));
            }
            if let Some((a, b)) = value.split_once('/') {
                let (a, b) = (a.parse::<u32>().ok()?, b.parse::<u32>().ok()?);
                return (b > 0).then(|| Length::Fraction(a as f32 / b as f32));
            }
            arbitrary_length(value)
        }
    }
}

/// An arbitrary length in brackets: `[4px]`, `[1.5rem]`, or `[50%]`.
pub(crate) fn arbitrary_length(value: &str) -> Option<Length> {
    let inner = value.strip_prefix('[')?.strip_suffix(']')?;
    // theme(--radius-sm) and --theme(--radius-sm): a theme variable, which must exist.
    if let Some(name) = inner
        .strip_prefix("theme(")
        .or_else(|| inner.strip_prefix("--theme("))
        .and_then(|v| v.strip_suffix(')'))
        .and_then(|v| v.strip_prefix("--"))
    {
        let value = var_value(name)?;
        if let Some(percent) = value.strip_suffix('%') {
            return Some(Length::Fraction(percent.parse::<f32>().ok()? / 100.));
        }
        return css_px(value).map(Length::Px);
    }
    // --spacing(N): N spacing steps.
    if let Some(steps) = inner.strip_prefix("--spacing(").and_then(|v| v.strip_suffix(')')) {
        return Some(Length::Px(number(steps)? * tokens::theme().spacing?));
    }
    if let Some(percent) = inner.strip_suffix('%') {
        return Some(Length::Fraction(percent.parse::<f32>().ok()? / 100.));
    }
    // `16ch`: sixteen zeros wide in the class list's font.
    if let Some(count) = inner.strip_suffix("ch") {
        return ch_length(number(count)?);
    }
    css_px(inner).map(Length::Px)
}

#[derive(Clone, Copy)]
pub(crate) enum Length {
    Px(f32),
    Fluid(tokens::Fluid),
    /// A fraction of the parent, as `full` (1) or `3/4`.
    Fraction(f32),
    Auto,
}

impl Length {
    /// The same length pointing the other way, for `-m-4` and `-top-1/2`.
    pub(crate) fn negated(self) -> Option<Length> {
        match self {
            Length::Px(px) => Some(Length::Px(-px)),
            Length::Fraction(f) => Some(Length::Fraction(-f)),
            Length::Fluid(_) | Length::Auto => None,
        }
    }
}

impl Length {
    pub(crate) fn tokens(&self) -> TokenStream {
        match self {
            Length::Px(px) => quote!(::gpui_utils::gpui::px(#px)),
            Length::Fluid(fluid) => fluid_px(fluid),
            Length::Fraction(f) => quote!(::gpui_utils::gpui::relative(#f)),
            Length::Auto => quote!(::gpui_utils::gpui::Length::Auto),
        }
    }
}
