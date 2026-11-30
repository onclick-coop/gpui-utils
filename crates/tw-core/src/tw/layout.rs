//! Layout classes: display, position, sizing, spacing, flex, and grid.

#[allow(unused_imports)]
use super::*;

/// Flex, grid, alignment, overflow, visibility, text, cursor, and logical-side utilities:
/// each maps to the GPUI method that sets the same field, or to a `TwExt` setter for fields
/// GPUI's `Styled` has no method for.
pub(crate) fn layout_utility(class: &str) -> Option<Vec<TokenStream>> {
    // Tailwind v3 names v4 still accepts, mapped to their v4 forms.
    let (sign, unsigned) = class.strip_prefix('-').map_or(("", class), |rest| ("-", rest));
    let legacy = if let Some(rest) = unsigned.strip_prefix("start-") {
        Some(format!("{sign}inset-s-{rest}"))
    } else if let Some(rest) = unsigned.strip_prefix("end-") {
        Some(format!("{sign}inset-e-{rest}"))
    } else if let Some(rest) = class.strip_prefix("flex-grow") {
        Some(format!("grow{rest}"))
    } else if let Some(rest) = class.strip_prefix("flex-shrink") {
        Some(format!("shrink{rest}"))
    } else if class == "overflow-ellipsis" {
        Some("text-ellipsis".to_owned())
    } else {
        None
    };
    if let Some(v4) = legacy {
        return layout_utility(&v4).or_else(|| utility(&v4));
    }
    // max-w-screen-<breakpoint>: the breakpoint's width.
    if let Some(name) = class.strip_prefix("max-w-screen-") {
        let px = tokens::theme().breakpoints.get(name).copied()?;
        return Some(vec![quote!(.max_w(::gpui_utils::gpui::px(#px)))]);
    }
    let call = |method: &str| {
        let method = syn::Ident::new(method, proc_macro2::Span::call_site());
        Some(vec![quote!(.#method())])
    };
    let gpui = quote!(::gpui_utils::gpui);
    let keyword = match class {
        "flex-auto" => "flex_auto",
        "flex-initial" => "flex_initial",
        "flex-row-reverse" => "flex_row_reverse",
        "flex-col-reverse" => "flex_col_reverse",
        "flex-wrap-reverse" => "flex_wrap_reverse",
        "flex-nowrap" => "flex_nowrap",
        "items-baseline" => "items_baseline",
        "self-start" => "self_start",
        "self-end" => "self_end",
        "self-center" => "self_center",
        "self-stretch" => "self_stretch",
        "self-baseline" => "self_baseline",
        "content-normal" => "content_normal",
        "content-end" => "content_end",
        "content-between" => "content_between",
        "content-around" => "content_around",
        "content-evenly" => "content_evenly",
        "content-stretch" => "content_stretch",
        "justify-around" => "justify_around",
        "justify-evenly" => "justify_evenly",
        "italic" => "italic",
        "not-italic" => "not_italic",
        "underline" => "underline",
        "line-through" => "line_through",
        "no-underline" => "text_decoration_none",
        "text-left" | "text-start" => "text_left",
        "text-center" => "text_center",
        "text-right" | "text-end" => "text_right",
        "whitespace-normal" => "whitespace_normal",
        "text-ellipsis" => "text_ellipsis",
        "visible" => "tw_visible",
        "justify-stretch" => "tw_justify_stretch",
        "self-auto" => "tw_self_auto",
        "line-clamp-none" => "tw_line_clamp_none",
        "bg-none" => "tw_bg_none",
        "invisible" => "tw_invisible",
        _ => "",
    };
    if !keyword.is_empty() {
        return call(keyword);
    }
    // Cursors GPUI has, by Tailwind's name.
    if let Some(name) = class.strip_prefix("cursor-") {
        let method = match name {
            "default" | "pointer" | "text" | "move" | "not-allowed" | "context-menu" | "crosshair" | "vertical-text" | "alias" | "copy"
            | "no-drop" | "grab" | "grabbing" | "ew-resize" | "ns-resize" | "nesw-resize" | "nwse-resize" | "col-resize" | "row-resize"
            | "n-resize" | "e-resize" | "s-resize" | "w-resize" => format!("cursor_{}", name.replace('-', "_")),
            _ => return None,
        };
        return call(&method);
    }
    // Overflow on both axes or one: hidden, visible, and clip set the field; scroll and auto
    // need a stateful element and are handled with the other keywords.
    for (prefix, axes) in [("overflow-x-", "x"), ("overflow-y-", "y"), ("overflow-", "xy")] {
        if let Some(value) = class.strip_prefix(prefix) {
            let overflow = match value {
                "hidden" => quote!(#gpui::Overflow::Hidden),
                "visible" => quote!(#gpui::Overflow::Visible),
                "clip" => quote!(#gpui::Overflow::Clip),
                "scroll" => {
                    return call(match axes {
                        "x" => "overflow_x_scroll",
                        "y" => "overflow_y_scroll",
                        _ => "overflow_scroll",
                    });
                }
                _ => return None,
            };
            let (x, y) = (axes.contains('x'), axes.contains('y'));
            return Some(vec![quote!(.tw_overflow(#x, #y, #overflow))]);
        }
    }
    if let Some(n) = class.strip_prefix("line-clamp-") {
        let n = n.strip_prefix('[').and_then(|n| n.strip_suffix(']')).unwrap_or(n);
        let n = n.parse::<usize>().ok().filter(|n| *n > 0)?;
        return Some(vec![quote!(.line_clamp(#n))]);
    }
    // grow, grow-N, shrink, shrink-N, flex-N (grow N, shrink 1, basis 0%), flex-a/b (basis a/b).
    let factor = |value: &str| -> Option<f32> {
        let inner = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')).unwrap_or(value);
        inner.parse::<u32>().ok().map(|n| n as f32)
    };
    if class == "grow" {
        return Some(vec![quote!(.flex_grow(1.))]);
    }
    if let Some(value) = class.strip_prefix("grow-") {
        let grow = factor(value)?;
        return Some(vec![quote!(.flex_grow(#grow))]);
    }
    if class == "shrink" {
        return Some(vec![quote!(.flex_shrink(1.))]);
    }
    if let Some(value) = class.strip_prefix("shrink-") {
        let shrink = factor(value)?;
        return Some(vec![quote!(.flex_shrink(#shrink))]);
    }
    if let Some(value) = class.strip_prefix("flex-") {
        let value = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')).unwrap_or(value);
        if let Some(grow) = value.parse::<u32>().ok().map(|n| n as f32) {
            return Some(vec![quote!(.flex_grow(#grow)), quote!(.flex_shrink(1.)), quote!(.flex_basis(#gpui::relative(0.)))]);
        }
        if let Some((a, b)) = value.split_once('/') {
            let fraction = a.parse::<u32>().ok()? as f32 / b.parse::<u32>().ok().filter(|b| *b > 0)? as f32;
            return Some(vec![quote!(.flex_grow(1.)), quote!(.flex_shrink(1.)), quote!(.flex_basis(#gpui::relative(#fraction)))]);
        }
    }
    if let Some(value) = class.strip_prefix("basis-") {
        let length = match var_value(&format!("container-{value}")).and_then(css_px) {
            Some(px) if !tokens::theme().spacings.contains_key(value) => Length::Px(px),
            _ => spacing(value)?,
        }
        .tokens();
        return Some(vec![quote!(.flex_basis(#length))]);
    }
    // place-content-*: align-content and justify-content together.
    if let Some(value) = class.strip_prefix("place-content-") {
        let (align, justify) = match value {
            "center" => ("content_center", "justify_center"),
            "start" => ("content_start", "justify_start"),
            "end" => ("content_end", "justify_end"),
            "between" => ("content_between", "justify_between"),
            "around" => ("content_around", "justify_around"),
            "evenly" => ("content_evenly", "justify_evenly"),
            "stretch" => ("content_stretch", "tw_justify_stretch"),
            _ => return None,
        };
        let (align, justify) =
            (syn::Ident::new(align, proc_macro2::Span::call_site()), syn::Ident::new(justify, proc_macro2::Span::call_site()));
        return Some(vec![quote!(.#align()), quote!(.#justify())]);
    }
    // Logical sizes, in horizontal writing: inline is width, block is height.
    for (logical, physical) in [
        ("min-inline-", "min-w-"),
        ("max-inline-", "max-w-"),
        ("min-block-", "min-h-"),
        ("max-block-", "max-h-"),
        ("inline-", "w-"),
        ("block-", "h-"),
    ] {
        if let Some(value) = class.strip_prefix(logical) {
            let physical = format!("{physical}{value}");
            return layout_utility(&physical).or_else(|| utility(&physical));
        }
    }
    // A theme's --width-* names widths.
    if let Some(px) = class.strip_prefix("w-").and_then(|name| var_value(&format!("width-{name}"))).and_then(css_px) {
        return Some(vec![quote!(.w(#gpui::px(#px)))]);
    }
    // w-xl, min-w-xl: Tailwind's container widths, below a theme spacing of the same name.
    for (prefix, method) in [("w-", "w"), ("min-w-", "min_w")] {
        if let Some(name) = class.strip_prefix(prefix)
            && !tokens::theme().spacings.contains_key(name)
            && let Some(px) = var_value(&format!("container-{name}")).and_then(css_px)
        {
            let method = syn::Ident::new(method, proc_macro2::Span::call_site());
            return Some(vec![quote!(.#method(#gpui::px(#px)))]);
        }
    }
    if class == "justify-normal" {
        return Some(vec![quote!(.tw_justify_normal())]);
    }
    if class == "grid-cols-none" || class == "grid-rows-none" {
        // No explicit tracks, which is GPUI's default.
        return Some(vec![]);
    }
    if let Some(px) = class
        .strip_prefix("outline-[")
        .and_then(|v| v.strip_suffix(']'))
        .and_then(|v| v.strip_suffix("px"))
        .and_then(|v| v.parse::<f32>().ok())
    {
        return Some(vec![quote!(.outline_width(#px))]);
    }
    if class == "max-w-none" {
        return Some(vec![quote!(.max_w(#gpui::Length::Auto))]);
    }
    if class == "max-h-none" {
        return Some(vec![quote!(.max_h(#gpui::Length::Auto))]);
    }
    // translate-x-* and translate-y-*, with fractions and a sign: a relative offset, as
    // GPUI has no transforms.
    let (negative, unsigned) = class.strip_prefix('-').map_or((false, class), |rest| (true, rest));
    // translate-<value> moves on both axes.
    if let Some(value) = unsigned.strip_prefix("translate-")
        && !value.starts_with("x-")
        && !value.starts_with("y-")
        && !value.starts_with("z-")
    {
        let length = spacing(value)?;
        let length = if negative { length.negated()? } else { length };
        let (left, top) = (length.tokens(), length.tokens());
        return Some(vec![quote!(.relative()), quote!(.left(#left)), quote!(.top(#top))]);
    }
    for (prefix, side) in [("translate-x-", "left"), ("translate-y-", "top")] {
        if let Some(value) = unsigned.strip_prefix(prefix) {
            let length = spacing(value)?;
            let length = if negative { length.negated()? } else { length }.tokens();
            let side = syn::Ident::new(side, proc_macro2::Span::call_site());
            return Some(vec![quote!(.relative()), quote!(.#side(#length))]);
        }
    }
    // A theme's --inset-* names offsets for top, right, bottom, and left.
    for (prefix, methods) in [
        ("inset-x-", &["left", "right"][..]),
        ("inset-y-", &["top", "bottom"][..]),
        ("inset-s-", &["left"][..]),
        ("inset-e-", &["right"][..]),
        ("inset-bs-", &["top"][..]),
        ("inset-be-", &["bottom"][..]),
        ("inset-", &["top", "right", "bottom", "left"][..]),
        ("top-", &["top"][..]),
        ("right-", &["right"][..]),
        ("bottom-", &["bottom"][..]),
        ("left-", &["left"][..]),
    ] {
        if let Some(px) = unsigned.strip_prefix(prefix).and_then(|name| var_value(&format!("inset-{name}"))).and_then(css_px) {
            let px = if negative { -px } else { px };
            return Some(
                methods
                    .iter()
                    .map(|m| {
                        let m = syn::Ident::new(m, proc_macro2::Span::call_site());
                        quote!(.#m(#gpui::px(#px)))
                    })
                    .collect(),
            );
        }
    }
    // Grid placement: col-span-N, col-span-full, col-start-N, col-end-N (with auto, a sign,
    // brackets, or a theme name, as --grid-column-start-custom), and the same for rows.
    // A bare col-N or row-N is the start line.
    let (negative, unsigned) = class.strip_prefix('-').map_or((false, class), |rest| (true, rest));
    for axis in ["col", "row"] {
        let Some(rest) = unsigned.strip_prefix(axis).and_then(|r| r.strip_prefix('-')) else { continue };
        let line = |value: &str, part: &str| -> Option<i16> {
            let inner = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')).unwrap_or(value);
            // A bare value is a plain integer; the sign goes before the class (-col-start-4).
            if inner.starts_with('-') {
                return None;
            }
            let n = match inner.parse::<i16>() {
                Ok(n) => n,
                Err(_) => {
                    let long = if axis == "col" { "column" } else { "row" };
                    var_value(&format!("grid-{long}-{part}-{inner}"))?.trim().parse::<i16>().ok()?
                }
            };
            Some(if negative { -n } else { n })
        };
        let method = |name: &str| syn::Ident::new(&format!("{axis}_{name}"), proc_macro2::Span::call_site());
        if let Some(span) = rest.strip_prefix("span-") {
            if negative {
                return None;
            }
            if span == "full" {
                let m = method("span_full");
                return Some(vec![quote!(.#m())]);
            }
            let inner = span.strip_prefix('[').and_then(|v| v.strip_suffix(']')).unwrap_or(span);
            let n = inner.parse::<u16>().ok().filter(|n| *n > 0)?;
            let m = method("span");
            return Some(vec![quote!(.#m(#n))]);
        }
        for part in ["start", "end"] {
            if let Some(value) = rest.strip_prefix(part).and_then(|r| r.strip_prefix('-')) {
                if value == "auto" && !negative {
                    let m = method(&format!("{part}_auto"));
                    return Some(vec![quote!(.#m())]);
                }
                let n = line(value, part)?;
                let m = method(part);
                return Some(vec![quote!(.#m(#n))]);
            }
        }
        // col-[span_123/span_123]: a span from an auto start.
        if let Some(n) = rest
            .strip_prefix("[span_")
            .and_then(|r| r.strip_suffix(']'))
            .and_then(|r| r.split_once("/span_"))
            .filter(|(a, b)| a == b)
            .and_then(|(a, _)| a.parse::<u16>().ok())
        {
            let m = method("span");
            return Some(vec![quote!(.#m(#n))]);
        }
        if rest == "auto" && !negative {
            let (start, end) = (method("start_auto"), method("end_auto"));
            return Some(vec![quote!(.#start()), quote!(.#end())]);
        }
        if let Ok(n) = rest.parse::<i16>() {
            let n = if negative { -n } else { n };
            let m = method("start");
            return Some(vec![quote!(.#m(#n))]);
        }
    }
    if let Some(n) = class.strip_prefix("grid-rows-") {
        let n = n.parse::<u16>().ok().filter(|n| *n > 0)?;
        return Some(vec![quote!(.grid_rows(#n))]);
    }
    // Logical sides, read left to right: ms/me/ps/pe are left and right, the block sides
    // (mbs/mbe/pbs/pbe, inset-bs/be) top and bottom. inset, inset-x, and inset-y set several.
    let sides: &[(&str, &[&str])] = &[
        ("inset-x-", &["left", "right"]),
        ("inset-y-", &["top", "bottom"]),
        ("inset-s-", &["left"]),
        ("inset-e-", &["right"]),
        ("inset-bs-", &["top"]),
        ("inset-be-", &["bottom"]),
        ("inset-", &["top", "right", "bottom", "left"]),
        ("mbs-", &["mt"]),
        ("mbe-", &["mb"]),
        ("ms-", &["ml"]),
        ("me-", &["mr"]),
        ("pbs-", &["pt"]),
        ("pbe-", &["pb"]),
        ("ps-", &["pl"]),
        ("pe-", &["pr"]),
    ];
    let (negative, unsigned) = match class.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, class),
    };
    for (prefix, methods) in sides {
        if let Some(value) = unsigned.strip_prefix(prefix) {
            // Only margins and offsets take a sign.
            if negative && prefix.starts_with('p') {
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
