//! `bg-linear-*`, `from-*`, and `to-*`, which together make one gradient background.

#[allow(unused_imports)]
use super::*;

/// `bg-linear-to-*`, `from-*`, and `to-*`, which together make one gradient background.
pub(crate) fn gradient_stop(class: &str, states: &[State], gradient: &mut Gradient) -> Option<()> {
    // A gradient has one hovered pair of stops, shared by hover and focus-visible; plain focus has none.
    if states.contains(&State::Focus) {
        return None;
    }
    // `/srgb` and `/oklab` choose the interpolation space; Oklab is Tailwind's default.
    let (class, space) = match class.rsplit_once('/') {
        Some((base, space @ ("srgb" | "oklab"))) if class.contains("bg-linear-") => (base, Some(space)),
        _ => (class, None),
    };
    if class.contains("bg-linear-") {
        gradient.srgb = space == Some("srgb");
    }
    // bg-gradient-to-* is Tailwind v3's name for bg-linear-to-*.
    let renamed;
    let class = match class.strip_prefix("bg-gradient-to-") {
        Some(direction) => {
            renamed = format!("bg-linear-to-{direction}");
            renamed.as_str()
        }
        None => class,
    };
    if let Some(direction) = class.strip_prefix("bg-linear-to-") {
        // Corners take the 45° diagonals, as a square element's corners lie.
        gradient.angle = Some(match direction {
            "t" => 0.,
            "tr" => 45.,
            "r" => 90.,
            "br" => 135.,
            "b" => 180.,
            "bl" => 225.,
            "l" => 270.,
            "tl" => 315.,
            _ => return None,
        });
        return Some(());
    }
    // bg-linear-[125deg], bg-linear-[1.3rad], bg-linear-[to_bottom], with a sign for angles.
    let (negative_angle, unsigned_class) = class.strip_prefix('-').map_or((false, class), |rest| (true, rest));
    if let Some(inner) = unsigned_class.strip_prefix("bg-linear-[").and_then(|v| v.strip_suffix(']')) {
        if negative_angle && inner.starts_with("to_") {
            return None;
        }
        let angle = if let Some(deg) = inner.strip_suffix("deg") {
            deg.parse::<f32>().ok()?
        } else if let Some(rad) = inner.strip_suffix("rad") {
            rad.parse::<f32>().ok()?.to_degrees()
        } else {
            match inner.strip_prefix("to_")? {
                "top" => 0.,
                "right" => 90.,
                "bottom" => 180.,
                "left" => 270.,
                _ => return None,
            }
        };
        gradient.angle = Some(if negative_angle { (360. - angle).rem_euclid(360.) } else { angle });
        return Some(());
    }
    // bg-linear-<angle> and -bg-linear-<angle>, in degrees.
    let (negative, unsigned) = class.strip_prefix('-').map_or((false, class), |rest| (true, rest));
    if let Some(angle) = unsigned.strip_prefix("bg-linear-") {
        let angle = angle.parse::<u32>().ok()? as f32;
        gradient.angle = Some(if negative { (360. - angle) % 360. } else { angle });
        return Some(());
    }
    let (is_from, color) = match (class.strip_prefix("from-"), class.strip_prefix("to-")) {
        (Some(color), _) => (true, color),
        (_, Some(color)) => (false, color),
        _ => return None,
    };
    // from-5%, to-[50%]: a stop's position, which takes no state.
    let position = color.strip_prefix('[').and_then(|c| c.strip_suffix(']')).unwrap_or(color);
    if let Some(percent) = position.strip_suffix('%').and_then(|p| if position == color { number(p) } else { p.parse::<f32>().ok() }) {
        if percent > 100. {
            return None;
        }
        if is_from {
            gradient.from_position = Some(percent / 100.);
        } else {
            gradient.to_position = Some(percent / 100.);
        }
        return Some(());
    }
    let color = color_value(color)?;
    for state in states {
        match (state, is_from) {
            (State::Base, true) => gradient.from = Some(color),
            (State::Base, false) => gradient.to = Some(color),
            (_, true) => gradient.hover_from = Some(color),
            (_, false) => gradient.hover_to = Some(color),
        }
    }
    Some(())
}

/// Emits the gradient as a background, which replaces any flat `bg-*` color, as CSS layers it on top.
pub(crate) fn finish_gradient(styles: &mut Styles) {
    let gradient = &styles.gradient;
    let Some(angle) = gradient.angle else { return };
    let space = if gradient.srgb { quote!(Srgb) } else { quote!(Oklab) };
    let (from_at, to_at) = (gradient.from_position.unwrap_or(0.), gradient.to_position.unwrap_or(1.));
    let to_tokens = |from: [f32; 4], to: [f32; 4]| {
        let from = rgba(from);
        let to = rgba(to);
        quote!(.bg(::gpui_utils::gpui::linear_gradient(#angle, ::gpui_utils::gpui::linear_color_stop(#from, #from_at), ::gpui_utils::gpui::linear_color_stop(#to, #to_at)).color_space(::gpui_utils::gpui::ColorSpace::#space)))
    };
    if let (Some(from), Some(to)) = (gradient.from, gradient.to) {
        styles.base.push(to_tokens(from, to));
    }
    if let (Some(from), Some(to)) = (gradient.hover_from, gradient.hover_to) {
        let call = to_tokens(from, to);
        styles.hover.push(call.clone());
        styles.focus_visible.push(call);
    }
}
