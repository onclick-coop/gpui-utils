//! Shadow and ring classes, combined per state into Tailwind's layer order.

#[allow(unused_imports)]
use super::*;

/// Shadow and ring classes, which combine per state whatever their order, as Tailwind's
/// CSS variables do: `shadow-*` and `inset-shadow-*` (a theme name, `none`, or `[...]`, with
/// `/alpha`, or a color), `ring`, `ring-N`, `ring-inset`, `ring-<color>`, `ring-offset-N`,
/// `ring-offset-<color>`, `inset-ring`, `inset-ring-N`, and `inset-ring-<color>`.
pub(crate) fn shadow_class(class: &str, states: &[State], shadows: &mut Vec<(State, Layers)>) -> Option<()> {
    enum Change {
        List(bool, Vec<Shadow>, Option<f32>),
        ListColor(bool, [f32; 4]),
        RingWidth(f32),
        RingColor([f32; 4]),
        RingInset,
        OffsetWidth(f32),
        OffsetColor([f32; 4]),
        InsetRingWidth(f32),
        InsetRingColor([f32; 4]),
    }
    // A color, from the utility's theme namespace (--ring-color-*) or the palette.
    let color = |namespace: &str, spec: &str| -> Option<[f32; 4]> {
        let (name, modifier) = split_modifier(spec).map_or((spec, None), |(n, m)| (n, Some(m)));
        if let Some(mut color) = var_value(&format!("{namespace}-{name}")).and_then(hex_color) {
            if let Some(m) = modifier {
                color[3] *= alpha_value(m)?;
            }
            return Some(color);
        }
        color_value(spec)
    };
    let width = |value: &str| -> Option<f32> {
        if let Ok(n) = value.parse::<u32>() {
            return Some(n as f32);
        }
        match arbitrary_length(value)? {
            Length::Px(px) => Some(px),
            _ => None,
        }
    };
    // A shadow list: a theme name under `namespace`, `none`, or `[...]`, with an optional alpha.
    let list = |namespace: &str, value: &str| -> Option<(Vec<Shadow>, Option<f32>)> {
        let (name, modifier) = split_modifier(value).map_or((value, None), |(n, m)| (n, Some(m)));
        let list = if name == "none" {
            Vec::new()
        } else if let Some(inner) = name.strip_prefix('[').and_then(|n| n.strip_suffix(']')) {
            if inner.contains("var(") {
                return None;
            }
            parse_shadows(&inner.replace('_', " "))?
        } else if name.is_empty() {
            parse_shadows(var_value(namespace)?)?
        } else {
            parse_shadows(var_value(&format!("{namespace}-{name}"))?)?
        };
        let alpha = match modifier {
            Some(m) => Some(alpha_value(m)?),
            None => None,
        };
        Some((list, alpha))
    };
    let change = if let Some(value) = class.strip_prefix("inset-shadow-").or((class == "inset-shadow").then_some("")) {
        match list("inset-shadow", value) {
            Some((mut list, alpha)) => {
                list.iter_mut().for_each(|s| s.inset = true);
                Change::List(true, list, alpha)
            }
            None => Change::ListColor(true, color("inset-shadow-color", value)?),
        }
    } else if let Some(value) = class.strip_prefix("shadow-") {
        match list("shadow", value) {
            Some((list, alpha)) => Change::List(false, list, alpha),
            None => Change::ListColor(false, color("box-shadow-color", value)?),
        }
    } else if class == "inset-ring" {
        Change::InsetRingWidth(1.)
    } else if let Some(value) = class.strip_prefix("inset-ring-") {
        match width(value) {
            Some(w) => Change::InsetRingWidth(w),
            None => Change::InsetRingColor(color("ring-color", value)?),
        }
    } else if let Some(value) = class.strip_prefix("ring-offset-") {
        match width(value) {
            Some(w) => Change::OffsetWidth(w),
            None => Change::OffsetColor(color("ring-offset-color", value)?),
        }
    } else if class == "ring" {
        // `ring` takes the theme's --default-ring-width, 1px by default.
        Change::RingWidth(var_value("default-ring-width").and_then(css_px).unwrap_or(1.))
    } else if class == "ring-inset" {
        Change::RingInset
    } else {
        let value = class.strip_prefix("ring-")?;
        match width(value) {
            Some(w) => Change::RingWidth(w),
            None => Change::RingColor(color("ring-color", value)?),
        }
    };
    for state in states {
        let layers = match shadows.iter().position(|(s, _)| s == state) {
            Some(i) => &mut shadows[i].1,
            None => {
                shadows.push((*state, Layers::default()));
                &mut shadows.last_mut().unwrap().1
            }
        };
        match &change {
            Change::List(inset, list, alpha) => {
                let spec = if *inset { &mut layers.inset_shadow } else { &mut layers.shadow };
                spec.list = Some(list.clone());
                if alpha.is_some() {
                    spec.alpha = *alpha;
                }
            }
            Change::ListColor(inset, c) => {
                let spec = if *inset { &mut layers.inset_shadow } else { &mut layers.shadow };
                spec.color = Some(*c);
            }
            Change::RingWidth(w) => layers.ring.0 = Some(*w),
            Change::RingColor(c) => layers.ring.1 = Some(*c),
            Change::RingInset => layers.ring.2 = true,
            Change::OffsetWidth(w) => layers.ring_offset.0 = Some(*w),
            Change::OffsetColor(c) => layers.ring_offset.1 = Some(*c),
            Change::InsetRingWidth(w) => layers.inset_ring.0 = Some(*w),
            Change::InsetRingColor(c) => layers.inset_ring.1 = Some(*c),
        }
    }
    Some(())
}

/// A CSS box-shadow list: `[inset] x y [blur [spread]] [color]`, comma separated. Colors are
/// `rgb(r g b / a)`, hex, or theme colors; a shadow written without one is black.
pub(crate) fn parse_shadows(value: &str) -> Option<Vec<Shadow>> {
    let mut out = Vec::new();
    let mut depth = 0;
    let mut current = String::new();
    let mut parts = Vec::new();
    for ch in value.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(ch);
    }
    parts.push(current);
    for part in parts {
        let mut words = Vec::new();
        let mut depth = 0;
        let mut word = String::new();
        for ch in part.trim().chars() {
            match ch {
                '(' => depth += 1,
                ')' => depth -= 1,
                ' ' if depth == 0 => {
                    if !word.is_empty() {
                        words.push(std::mem::take(&mut word));
                    }
                    continue;
                }
                _ => {}
            }
            word.push(ch);
        }
        if !word.is_empty() {
            words.push(word);
        }
        let inset = words.first().is_some_and(|w| w == "inset");
        if inset {
            words.remove(0);
        }
        let mut lengths = Vec::new();
        let mut color = None;
        for word in &words {
            if let Some(px) = css_px(word).or_else(|| (word == "0").then_some(0.)) {
                lengths.push(px);
            } else {
                color = Some(css_color(word)?);
            }
        }
        if !(2..=4).contains(&lengths.len()) {
            return None;
        }
        out.push(Shadow {
            x: lengths[0],
            y: lengths[1],
            blur: lengths.get(2).copied().unwrap_or(0.),
            spread: lengths.get(3).copied().unwrap_or(0.),
            // CSS draws a shadow with no color in currentColor; Tailwind's arbitrary shadows
            // default to its shadow color, which is black.
            color: color.unwrap_or([0., 0., 0., 1.]),
            inset,
        });
    }
    Some(out)
}

/// `rgb(r g b)`, `rgb(r g b / a)`, a hex color, or a theme color, as channels from 0 to 1.
pub(crate) fn css_color(value: &str) -> Option<[f32; 4]> {
    if let Some(color) = hex_color(value) {
        return Some(color);
    }
    if let Some(inner) = value.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
        let (rgb, alpha) = inner.split_once('/').map_or((inner, None), |(c, a)| (c, Some(a.trim())));
        let channels: Vec<f32> = rgb.split_whitespace().map(|c| c.parse::<f32>().ok().map(|c| c / 255.)).collect::<Option<_>>()?;
        let alpha = match alpha {
            Some(a) => match a.strip_suffix('%') {
                Some(p) => p.parse::<f32>().ok()? / 100.,
                None => a.parse::<f32>().ok()?,
            },
            None => 1.,
        };
        return (channels.len() == 3).then(|| [channels[0], channels[1], channels[2], alpha]);
    }
    color_value(value)
}

/// Emits each state's shadow layers into the box-shadow slots after the halo's and outline's.
/// A ring or inset ring with no color is drawn black, where CSS uses `currentColor`.
pub(crate) fn finish_shadows(styles: &mut Styles) {
    for (state, layers) in std::mem::take(&mut styles.shadows) {
        let black = [0., 0., 0., 1.];
        let mut all: Vec<Shadow> = Vec::new();
        let list = |spec: &ShadowSpec| -> Vec<Shadow> {
            spec.list
                .iter()
                .flatten()
                .map(|shadow| {
                    let mut shadow = *shadow;
                    if let Some(c) = spec.color {
                        shadow.color = c;
                    }
                    if let Some(alpha) = spec.alpha {
                        shadow.color[3] = alpha;
                    }
                    shadow
                })
                .collect()
        };
        let ring = |spread: f32, color: [f32; 4], inset: bool| Shadow { x: 0., y: 0., blur: 0., spread, color, inset };
        all.extend(list(&layers.inset_shadow));
        if let Some(w) = layers.inset_ring.0 {
            all.push(ring(w, layers.inset_ring.1.unwrap_or(black), true));
        }
        let (ring_width, ring_color, ring_inset) = layers.ring;
        let offset = layers.ring_offset.0.unwrap_or(0.);
        if layers.ring_offset.0.is_some() {
            all.push(ring(offset, layers.ring_offset.1.unwrap_or([1., 1., 1., 1.]), ring_inset));
        }
        if let Some(w) = ring_width {
            all.push(ring(w + offset, ring_color.unwrap_or(black), ring_inset));
        }
        all.extend(list(&layers.shadow));
        let set_anything = layers.shadow.list.is_some()
            || layers.inset_shadow.list.is_some()
            || layers.inset_ring.0.is_some()
            || ring_width.is_some()
            || layers.ring_offset.0.is_some();
        if !set_anything {
            // A color or alpha alone has no shadow to change.
            continue;
        }
        let shadows = all.iter().map(|shadow| {
            let color = rgba(shadow.color);
            let Shadow { x, y, blur, spread, inset, .. } = *shadow;
            quote!(::gpui_utils::gpui::BoxShadow {
                color: #color.into(),
                offset: ::gpui_utils::gpui::point(::gpui_utils::gpui::px(#x), ::gpui_utils::gpui::px(#y)),
                blur_radius: ::gpui_utils::gpui::px(#blur),
                spread_radius: ::gpui_utils::gpui::px(#spread),
                inset: #inset,
            })
        });
        let call = quote!(.tw_shadows(vec![#(#shadows),*]));
        match state {
            State::Base => styles.base.push(call),
            State::Hover => styles.hover.push(call),
            State::Focus => styles.focus.push(call),
            State::FocusVisible => styles.focus_visible.push(call),
        }
    }
}
