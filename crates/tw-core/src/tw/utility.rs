//! Every other class: typography, color, borders, effects, transitions, and theme variables.

#[allow(unused_imports)]
use super::*;

/// Transition, duration, delay, and easing classes, which `tw!` accepts and records but
/// doesn't animate yet. Each takes Tailwind's own values and no `/` modifier.
pub(crate) fn is_transition(class: &str) -> bool {
    let arbitrary = |value: &str| value.starts_with('[') && value.ends_with(']') || value.starts_with('(') && value.ends_with(')');
    if class == "transition" {
        return true;
    }
    if let Some(value) = class.strip_prefix("transition-") {
        return matches!(value, "none" | "all" | "colors" | "opacity" | "shadow" | "transform") || arbitrary(value);
    }
    if let Some(value) = class.strip_prefix("duration-").or_else(|| class.strip_prefix("delay-")) {
        return value.parse::<u32>().is_ok() || arbitrary(value) || value == "initial" || tokens::theme().durations.contains_key(value);
    }
    if let Some(value) = class.strip_prefix("ease-") {
        return matches!(value, "linear" | "initial") || tokens::theme().easings.contains_key(value) || arbitrary(value);
    }
    false
}

pub(crate) fn var_utility(utility: &str, var: &str) -> Option<Vec<TokenStream>> {
    match utility {
        "text" => {
            if let Some(color) = tokens::theme().colors.get(var).copied() {
                let color = rgba(color);
                return Some(vec![quote!(.text_color(#color))]);
            }
            let px = css_px(var_value(var)?)?;
            Some(vec![quote!(.text_size(::gpui_utils::gpui::px(#px)))])
        }
        "leading" => {
            let value = var_value(var)?;
            if let Some(px) = css_px(value) {
                return Some(vec![quote!(.line_height(::gpui_utils::gpui::px(#px)))]);
            }
            let ratio = css_number(value)?;
            Some(vec![quote!(.line_height(::gpui_utils::gpui::relative(#ratio)))])
        }
        "font" => {
            let weight = css_number(var_value(var)?)?;
            Some(vec![quote!(.font_weight(::gpui_utils::gpui::FontWeight(#weight)))])
        }
        // Letter spacing has no GPUI equivalent.
        "tracking" => Some(vec![]),
        _ => None,
    }
}

/// `rounded`, `rounded-<value>`, `rounded-<side>`, and `rounded-<side>-<value>`: sides and
/// corners (`t`, `tl`, and the logical `s`, `ss`, ..., read left to right), with a theme
/// radius, `none`, `full`, or an arbitrary length.
pub(crate) fn rounded(class: &str) -> Option<Vec<TokenStream>> {
    const SIDES: &[(&str, &str)] = &[
        ("tl", "rounded_tl"),
        ("tr", "rounded_tr"),
        ("br", "rounded_br"),
        ("bl", "rounded_bl"),
        ("ss", "rounded_tl"),
        ("se", "rounded_tr"),
        ("ee", "rounded_br"),
        ("es", "rounded_bl"),
        ("t", "rounded_t"),
        ("r", "rounded_r"),
        ("b", "rounded_b"),
        ("l", "rounded_l"),
        ("s", "rounded_l"),
        ("e", "rounded_r"),
    ];
    let rest = class.strip_prefix("rounded").unwrap_or_default();
    let rest = rest.strip_prefix('-').unwrap_or(rest);
    let (method, value) = SIDES
        .iter()
        .find_map(|(side, method)| {
            if rest == *side {
                Some((*method, ""))
            } else {
                rest.strip_prefix(side).and_then(|v| v.strip_prefix('-')).map(|v| (*method, v))
            }
        })
        .unwrap_or(("rounded", rest));
    let theme = tokens::theme();
    let px: f32 = match value {
        // `rounded` alone takes the theme's --radius, 0.25rem by default.
        "" => var_value("radius").and_then(css_px).unwrap_or(4.),
        "none" => 0.,
        _ if theme.radii.contains_key(value) => theme.radii[value],
        // A theme's --radius-full wins above; otherwise Tailwind's `calc(infinity * 1px)`,
        // which GPUI's `rounded_full` stands in for with 9999px.
        "full" => 9999.,
        _ => match arbitrary_length(value)? {
            Length::Px(px) => px,
            _ => return None,
        },
    };
    let method = syn::Ident::new(method, proc_macro2::Span::call_site());
    Some(vec![quote!(.#method(::gpui_utils::gpui::px(#px)))])
}

/// Maps one utility class with no prefix to its style calls.
pub(crate) fn utility(class: &str) -> Option<Vec<TokenStream>> {
    let one = |call: TokenStream| Some(vec![call]);
    if let Some(calls) = layout_utility(class) {
        return Some(calls);
    }
    if let Some(ratio) = class.strip_prefix("aspect-") {
        return aspect(ratio);
    }
    // GPUI reserves this width for a scroll container's scrollbar in layout and draws nothing in it;
    // `thin` and `auto` take Chromium's widths on Linux.
    match class {
        "scrollbar-none" => return one(quote!(.scrollbar_width(::gpui_utils::gpui::px(0.)))),
        "scrollbar-thin" => return one(quote!(.scrollbar_width(::gpui_utils::gpui::px(11.)))),
        "scrollbar-auto" => return one(quote!(.scrollbar_width(::gpui_utils::gpui::px(15.)))),
        _ => {}
    }
    // Keywords with no value.
    match class {
        "flex" => return one(quote!(.flex())),
        "block" => return one(quote!(.block())),
        "hidden" => return one(quote!(.hidden())),
        "flex-col" => return one(quote!(.flex_col())),
        "flex-row" => return one(quote!(.flex_row())),
        "flex-wrap" => return one(quote!(.flex_wrap())),
        "flex-1" => return one(quote!(.flex_1())),
        "flex-none" => return one(quote!(.flex_none())),
        "grow" => return one(quote!(.flex_grow(1.))),
        "shrink-0" => return one(quote!(.flex_shrink_0())),
        "items-center" => return one(quote!(.items_center())),
        "items-start" => return one(quote!(.items_start())),
        "items-end" => return one(quote!(.items_end())),
        "items-stretch" => return Some(vec![]),
        "justify-center" => return one(quote!(.justify_center())),
        "justify-between" => return one(quote!(.justify_between())),
        "justify-start" => return one(quote!(.justify_start())),
        "justify-end" => return one(quote!(.justify_end())),
        "place-items-center" => return Some(vec![quote!(.items_center()), quote!(.justify_center())]),
        "relative" => return one(quote!(.relative())),
        "absolute" => return one(quote!(.absolute())),
        "inset-0" => return Some(vec![quote!(.top_0()), quote!(.right_0()), quote!(.bottom_0()), quote!(.left_0())]),
        "overflow-hidden" => return one(quote!(.overflow_hidden())),
        "whitespace-nowrap" => return one(quote!(.whitespace_nowrap())),
        "truncate" => return Some(vec![quote!(.overflow_hidden()), quote!(.whitespace_nowrap()), quote!(.text_ellipsis())]),
        // `border` takes the theme's --default-border-width, 1px by default.
        "border" => {
            let width = var_value("default-border-width").and_then(css_px).unwrap_or(1.);
            return one(quote!(.border(::gpui_utils::gpui::px(#width))));
        }
        "border-dashed" => return one(quote!(.border_dashed())),
        // A theme's --radius-full wins; otherwise Tailwind's `calc(infinity * 1px)`.
        "cursor-pointer" => return one(quote!(.cursor_pointer())),
        "cursor-not-allowed" => return one(quote!(.cursor_not_allowed())),
        "cursor-default" => return one(quote!(.cursor_default())),
        "underline" => return one(quote!(.underline())),
        "italic" => return one(quote!(.italic())),
        "bg-transparent" => return one(quote!(.bg(::gpui_utils::gpui::Rgba { r: 0., g: 0., b: 0., a: 0. }))),
        // A CSS grid with no column template fits its implicit column to the container, so text
        // wraps; GPUI's grid would grow it to the content, so `grid` takes one minmax(0, 1fr) column.
        "grid" => return Some(vec![quote!(.grid()), quote!(.grid_cols(1))]),
        "inline-flex" => return one(quote!(.flex())),
        "inline-block" => return one(quote!(.block())),
        "overflow-x-hidden" | "overflow-x-hidden!" => return one(quote!(.overflow_x_hidden())),
        "overflow-y-auto" => return one(quote!(.overflow_y_scroll())),
        "overflow-x-auto" => return one(quote!(.overflow_x_scroll())),
        // `overflow: auto` scrolls whichever axis overflows.
        "overflow-auto" => return one(quote!(.overflow_scroll())),
        // components' utility: a scrolling column with thin scrollbars.
        "scrollable-feed" => return one(quote!(.overflow_y_scroll())),
        // GPUI has no text transform, so the component uppercases its own text.
        "uppercase" => return Some(vec![]),
        // GPUI breaks a word too long for its line wherever it must, as overflow-wrap: anywhere does.
        "wrap-anywhere" => return Some(vec![]),
        "content-start" => return one(quote!(.content_start())),
        "content-center" => return one(quote!(.content_center())),
        // Styles with no GPUI equivalent that don't change layout: listed in the README's Differences.
        "transform" | "pointer-events-none" | "pointer-events-auto" | "outline-none" | "outline-solid" => return Some(vec![]),
        // `outline` alone: the theme's --default-outline-width, 1px by default.
        "outline" => {
            let width = var_value("default-outline-width").and_then(css_px).unwrap_or(1.);
            return one(quote!(.outline_width(#width)));
        }
        "outline-hidden" => return one(quote!(.outline_width(0.))),
        _ => {}
    }

    if let Some(cols) = class.strip_prefix("grid-cols-") {
        let cols = cols.parse::<u16>().ok().filter(|cols| *cols > 0)?;
        return one(quote!(.grid_cols(#cols)));
    }

    // Letter spacing has no GPUI equivalent: listed in the README's Differences. The value
    // must still be one Tailwind knows: a theme tracking, or an arbitrary value.
    if let Some(value) = class.strip_prefix("tracking-") {
        let known = tokens::theme().vars.contains_key(&format!("tracking-{value}"))
            || (value.starts_with('[') && value.ends_with(']'))
            || (value.starts_with('(') && value.ends_with(')'));
        return known.then(Vec::new);
    }

    // Arbitrary values that name a theme variable: text-(length:--x), text-(--x), leading-(--x), font-(--x).
    if let Some((utility, var)) = arbitrary_var(class) {
        return var_utility(utility, var);
    }

    // Font weights and families.
    if let Some(name) = class.strip_prefix("font-") {
        // font-[900] is a weight; font-[ui-sans-serif] and font-["arial_rounded"] a family.
        if let Some(inner) = name.strip_prefix('[').and_then(|n| n.strip_suffix(']')) {
            // A type hint picks weight or family: font-[number:600], font-[family-name:Inter].
            let (hint, inner) = match inner.split_once(':') {
                Some((hint @ ("number" | "family-name" | "generic-name"), rest)) => (Some(hint), rest),
                Some(_) => return None,
                None => (None, inner),
            };
            if inner.starts_with("var(") {
                return None;
            }
            if hint == Some("number") {
                let weight = inner.parse::<u16>().ok()? as f32;
                return one(quote!(.font_weight(::gpui_utils::gpui::FontWeight(#weight))));
            }
            if let (None, Ok(weight)) = (hint, inner.parse::<u16>()) {
                let weight = weight as f32;
                return one(quote!(.font_weight(::gpui_utils::gpui::FontWeight(#weight))));
            }
            if inner.starts_with("var(") {
                return None;
            }
            let family = inner.split(',').next()?.trim().trim_matches(['"', '\'']).replace('_', " ");
            return one(quote!(.font_family(#family)));
        }
        if let Some(weight) = tokens::theme().weights.get(name).copied() {
            return one(quote!(.font_weight(::gpui_utils::gpui::FontWeight(#weight))));
        }
        if let Some(family) = tokens::theme().fonts.get(name) {
            let first = family.first()?;
            return one(quote!(.font_family(#first)));
        }
        return None;
    }

    // Text: a fluid size, a size (with its line height), or a color.
    if let Some(name) = class.strip_prefix("text-") {
        if let Some(fluid) = tokens::theme().fluid_texts.get(name) {
            let (size, leading) = (fluid_px(&fluid.size), fluid_px(&fluid.leading));
            return one(quote!(.text_size(#size).line_height(::gpui_utils::gpui::DefiniteLength::from(#leading))));
        }
        // A theme's --text-color-* names colors for text alone.
        if let Some(color) =
            split_modifier(name).map_or(Some((name, None)), |(base, modifier)| Some((base, Some(modifier)))).and_then(|(base, modifier)| {
                let mut color = hex_color(var_value(&format!("text-color-{base}"))?)?;
                if let Some(modifier) = modifier {
                    color[3] *= alpha_value(modifier)?;
                }
                Some(color)
            })
        {
            let color = rgba(color);
            return one(quote!(.text_color(#color)));
        }
        // A size with a line-height modifier: text-sm/6 (spacing steps), text-sm/none (1),
        // text-sm/[20px]; and arbitrary sizes, text-[10px] and text-[10px]/none.
        if let Some((size_name, modifier, size)) = split_modifier(name).and_then(|(size_name, modifier)| {
            // Only a text size takes a line-height modifier; text-red-500/50 is a color.
            let size = match tokens::theme().texts.get(size_name) {
                Some([size, _]) => *size,
                None => match arbitrary_length(size_name)? {
                    Length::Px(px) => px,
                    _ => return None,
                },
            };
            Some((size_name, modifier, size))
        }) {
            let _ = size_name;
            let named = var_value(&format!("leading-{modifier}")).and_then(css_number);
            let leading = if let Some(ratio) = named {
                quote!(::gpui_utils::gpui::relative(#ratio))
            } else if modifier == "none" {
                quote!(::gpui_utils::gpui::relative(1.))
            } else if let Some(steps) = number(modifier) {
                let px = steps * tokens::theme().spacing?;
                quote!(::gpui_utils::gpui::px(#px))
            } else {
                match arbitrary_length(modifier)? {
                    Length::Px(px) => quote!(::gpui_utils::gpui::px(#px)),
                    _ => return None,
                }
            };
            return Some(vec![quote!(.text_size(::gpui_utils::gpui::px(#size))), quote!(.line_height(#leading))]);
        }
        if let Some(Length::Px(size)) = arbitrary_length(name) {
            return one(quote!(.text_size(::gpui_utils::gpui::px(#size))));
        }
        if let Some((size, leading)) = tokens::theme().texts.get(name).map(|[s, l]| (*s, *l)) {
            return Some(vec![
                quote!(.text_size(::gpui_utils::gpui::px(#size))),
                quote!(.line_height(::gpui_utils::gpui::relative(#leading))),
            ]);
        }
        let color = rgba(color_value(name)?);
        return one(quote!(.text_color(#color)));
    }

    if let Some(name) = class.strip_prefix("leading-") {
        // A theme's --leading-* wins over Tailwind's built-in names.
        if let Some(value) = var_value(&format!("leading-{name}")) {
            if let Some(ratio) = css_number(value) {
                return one(quote!(.line_height(::gpui_utils::gpui::relative(#ratio))));
            }
            if let Some(px) = css_px(value) {
                return one(quote!(.line_height(::gpui_utils::gpui::px(#px))));
            }
        }
        if let Some(steps) = number(name) {
            let px = steps * tokens::theme().spacing?;
            return one(quote!(.line_height(::gpui_utils::gpui::px(#px))));
        }
        let ratio: f32 = match name {
            "none" => 1.,
            "tight" => 1.25,
            "snug" => 1.375,
            "normal" => 1.5,
            "relaxed" => 1.625,
            "loose" => 2.,
            _ => return None,
        };
        return one(quote!(.line_height(::gpui_utils::gpui::relative(#ratio))));
    }

    if let Some(name) = class.strip_prefix("bg-") {
        // A theme's --background-color-* names colors for backgrounds alone.
        let namespaced = split_modifier(name).map_or((name, None), |(base, m)| (base, Some(m)));
        if let Some(mut color) = var_value(&format!("background-color-{}", namespaced.0)).and_then(hex_color) {
            if let Some(modifier) = namespaced.1 {
                color[3] *= alpha_value(modifier)?;
            }
            let color = rgba(color);
            return one(quote!(.bg(#color)));
        }
        let color = rgba(color_value(name)?);
        return one(quote!(.bg(#color)));
    }

    if let Some(name) = class.strip_prefix("opacity-") {
        let opacity = number(name)? / 100.;
        return one(quote!(.opacity(#opacity)));
    }

    // Borders: a width, a side with an optional width, or a color.
    if let Some(name) = class.strip_prefix("border-") {
        // A width in spacing-free numbers (`border-2`) or arbitrary pixels (`border-[3px]`).
        let border_width =
            |value: &str| number(value).or_else(|| value.strip_prefix('[')?.strip_suffix("px]")?.parse::<f32>().ok().filter(|w| *w >= 0.));
        if let Some(width) = border_width(name) {
            return one(quote!(.border(::gpui_utils::gpui::px(#width))));
        }
        // A side (t, r, b, l, or the x and y pairs) with an optional width: border-b, border-x-0.
        let sides: [(&str, &[&str]); 6] = [
            ("t", &["border_t"]),
            ("r", &["border_r"]),
            ("b", &["border_b"]),
            ("l", &["border_l"]),
            ("x", &["border_l", "border_r"]),
            ("y", &["border_t", "border_b"]),
        ];
        for (side, methods) in sides {
            let width = if name == side {
                Some(1.)
            } else {
                name.strip_prefix(side).and_then(|rest| rest.strip_prefix('-')).and_then(border_width)
            };
            if let Some(width) = width {
                return Some(
                    methods
                        .iter()
                        .map(|method| {
                            let method = syn::Ident::new(method, proc_macro2::Span::call_site());
                            quote!(.#method(::gpui_utils::gpui::px(#width)))
                        })
                        .collect(),
                );
            }
        }
        let color = rgba(color_value(name)?);
        return one(quote!(.border_color(#color)));
    }

    if class == "rounded" || class.starts_with("rounded-") {
        return rounded(class);
    }

    // drama-N sets the halo's spread in spacing steps; drama-<color>/<alpha> its color.
    if let Some(name) = class.strip_prefix("drama-") {
        if let Some(steps) = number(name) {
            let blur = steps * tokens::theme().spacing?;
            return one(quote!(.drama_spread(#blur)));
        }
        let color = rgba(color_value(name)?);
        return one(quote!(.drama_color(#color)));
    }

    // A negative offset draws the outline inside the element.
    if let Some(offset) = class.strip_prefix("-outline-offset-") {
        let offset = -number(offset)?;
        return one(quote!(.outline_offset(#offset)));
    }

    // The focus outline: a width, an offset, and a color, drawn as a ring.
    if let Some(name) = class.strip_prefix("outline-") {
        if let Some(offset) = name.strip_prefix("offset-") {
            let offset = number(offset)?;
            return one(quote!(.outline_offset(#offset)));
        }
        if let Some(width) = number(name) {
            return one(quote!(.outline_width(#width)));
        }
        // A theme's --outline-color-* names outline colors.
        let color = match split_modifier(name).map_or((name, None), |(n, m)| (n, Some(m))) {
            (base, modifier) if var_value(&format!("outline-color-{base}")).and_then(hex_color).is_some() => {
                let mut color = var_value(&format!("outline-color-{base}")).and_then(hex_color)?;
                if let Some(m) = modifier {
                    color[3] *= alpha_value(m)?;
                }
                rgba(color)
            }
            _ => rgba(color_value(name)?),
        };
        return one(quote!(.outline_color(#color)));
    }

    // max-w-<container>: Tailwind's container widths (max-w-7xl is --container-7xl).
    if let Some(name) = class.strip_prefix("max-w-") {
        // --spacing-* takes precedence over --container-*, as in Tailwind.
        let spacing = tokens::theme().spacings.contains_key(name);
        if let Some(px) = var_value(&format!("container-{name}")).and_then(css_px).filter(|_| !spacing) {
            return one(quote!(.max_w(::gpui_utils::gpui::px(#px))));
        }
    }

    // Fluid text from fluid.plugin.ts, sized from the window width at runtime.
    if let Some(name) = class.strip_prefix("text-")
        && let Some(fluid) = tokens::theme().fluid_texts.get(name)
    {
        let (size, leading) = (fluid_px(&fluid.size), fluid_px(&fluid.leading));
        return one(quote!(.text_size(#size).line_height(::gpui_utils::gpui::DefiniteLength::from(#leading))));
    }

    // Sizes, spacing, and gaps take a spacing value.
    let sized: &[(&str, &[&str])] = &[
        ("size-", &["w", "h"]),
        ("w-", &["w"]),
        ("h-", &["h"]),
        ("min-w-", &["min_w"]),
        ("min-h-", &["min_h"]),
        ("max-w-", &["max_w"]),
        ("max-h-", &["max_h"]),
        ("gap-x-", &["gap_x"]),
        ("gap-y-", &["gap_y"]),
        ("gap-", &["gap"]),
        ("px-", &["px"]),
        ("py-", &["py"]),
        ("pt-", &["pt"]),
        ("pr-", &["pr"]),
        ("pb-", &["pb"]),
        ("pl-", &["pl"]),
        ("p-", &["p"]),
        ("mx-", &["mx"]),
        ("my-", &["my"]),
        ("mt-", &["mt"]),
        ("mr-", &["mr"]),
        ("mb-", &["mb"]),
        ("ml-", &["ml"]),
        ("m-", &["m"]),
        ("top-", &["top"]),
        ("right-", &["right"]),
        ("bottom-", &["bottom"]),
        ("left-", &["left"]),
    ];
    // A leading `-` negates margins and offsets: `-m-4`, `-top-1/2`.
    let (negative, class) = match class.strip_prefix('-') {
        Some(rest)
            if ["m", "mx", "my", "mt", "mr", "mb", "ml", "top", "right", "bottom", "left"]
                .iter()
                .any(|p| rest.starts_with(&format!("{p}-"))) =>
        {
            (true, rest)
        }
        _ => (false, class),
    };
    for (prefix, methods) in sized {
        if let Some(value) = class.strip_prefix(prefix) {
            // Maximum sizes have no `auto` in Tailwind.
            if value == "auto" && prefix.starts_with("max-") {
                return None;
            }
            let length = spacing(value)?;
            let length = if negative { length.negated()? } else { length }.tokens();
            return Some(
                methods
                    .iter()
                    .map(|method| {
                        let method = syn::Ident::new(method, proc_macro2::Span::call_site());
                        quote!(.#method(#length))
                    })
                    .collect(),
            );
        }
    }
    None
}

/// `aspect-square`, `aspect-video`, `aspect-auto`, `aspect-4/3` and `aspect-[4/3]`, through GPUI's `aspect_ratio`.
pub(crate) fn aspect(value: &str) -> Option<Vec<TokenStream>> {
    let ratio = match value {
        "square" => 1.,
        "video" => 16. / 9.,
        "auto" => return Some(vec![quote!(.tw_aspect_auto())]),
        _ => {
            let inner = value.strip_prefix('[').and_then(|v| v.strip_suffix(']'));
            let text = inner.unwrap_or(value);
            let (width, height) = match text.split_once('/') {
                Some((w, h)) => (w.trim().parse::<f32>().ok()?, h.trim().parse::<f32>().ok()?),
                // A bare number is allowed only inside brackets, as `aspect-[1.5]`.
                None if inner.is_some() => (text.trim().parse::<f32>().ok()?, 1.),
                None => return None,
            };
            if inner.is_none() && (width.fract() != 0. || height.fract() != 0.) {
                return None;
            }
            if width <= 0. || height <= 0. {
                return None;
            }
            width / height
        }
    };
    // `[NaN]`, `[inf]`, an overflowing `[1e30/1e-30]` and an underflowing `[1e-30/1e30]` parse as
    // numbers but aren't ratios.
    if !(ratio.is_finite() && ratio > 0.) {
        return None;
    }
    Some(vec![quote!(.aspect_ratio(#ratio))])
}
