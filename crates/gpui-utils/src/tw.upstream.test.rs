//! Decision 4 in PLAN.md: every class Tailwind's design system knows, plus one sample per
//! variant and per arbitrary-value family, run through tw-core's parser and diffed with
//! docs/tailwind-unsupported.md; and each accepted class's computed style compared with the
//! CSS Tailwind gives for it. Pass is no difference.

use crate::test_support;

#[test]
#[ignore = "needs vp run check"]
fn tailwind_classes_match() {
    let _classes = test_support::upstream("tw");
    todo!("diff the upstream class list with tw-core's parser once `{}` writes it", test_support::UPSTREAM_COMMAND);
}

#[test]
#[ignore = "needs vp run check"]
fn tailwind_styles_match() {
    let _classes = test_support::upstream("tw");
    todo!("compare computed styles with Tailwind's CSS once `{}` writes it", test_support::UPSTREAM_COMMAND);
}

/// GPUI's computed `Style` written back as the CSS longhands Tailwind's expected output uses,
/// and a report of how each class compares, for `tailwind_styles_match`.
#[allow(dead_code)]
mod css {
    use gpui::{
        AbsoluteLength, AlignContent, AlignItems, DefiniteLength, Display, Fill, FlexDirection, FlexWrap, FontWeight, JustifyContent,
        Length, Overflow, Position, Refineable, Rgba, Style, Styled, WhiteSpace,
    };
    use std::collections::BTreeMap;

    /// The styles an element's classes produce.
    fn style_of(mut element: impl Styled) -> Style {
        let mut style = Style::default();
        style.refine(element.style());
        style
    }

    fn num(value: f32) -> String {
        let rounded = (value * 10000.).round() / 10000.;
        if rounded == rounded.trunc() { format!("{}", rounded as i64) } else { format!("{rounded}") }
    }

    fn absolute(length: AbsoluteLength) -> String {
        // GPUI's `rounded_full` is its stand-in for Tailwind's `calc(infinity * 1px)`.
        if length == AbsoluteLength::Pixels(gpui::px(9999.)) {
            return "infinity".into();
        }
        match length {
            AbsoluteLength::Pixels(px) => format!("{}px", num(f32::from(px))),
            AbsoluteLength::Rems(rems) => format!("{}px", num(rems.0 * 16.)),
        }
    }

    fn definite(length: DefiniteLength) -> String {
        match length {
            DefiniteLength::Absolute(length) => absolute(length),
            DefiniteLength::Fraction(fraction) => format!("{}%", num(fraction * 100.)),
        }
    }

    fn length(length: Length) -> String {
        match length {
            Length::Definite(length) => definite(length),
            Length::Auto => "auto".into(),
        }
    }

    fn rgba(color: impl Into<Rgba>) -> String {
        let c: Rgba = color.into();
        format!("rgba({}, {}, {}, {})", (c.r * 255.).round(), (c.g * 255.).round(), (c.b * 255.).round(), num(c.a))
    }

    fn return_debug(cursor: &gpui::CursorStyle) -> &'static str {
        Box::leak(format!("{cursor:?}").into_boxed_str())
    }

    /// The `Hsla { h, s, l, a }` after `key` in a Debug string.
    fn hsla_in(debug: &str, key: &str) -> Option<gpui::Hsla> {
        let rest = &debug[debug.find(key)? + key.len()..];
        let field = |name: &str| -> Option<f32> {
            let start = rest.find(&format!("{name}: "))? + name.len() + 2;
            let end = rest[start..].find([',', ' ', '}'])? + start;
            rest[start..end].parse().ok()
        };
        Some(gpui::hsla(field("h")?, field("s")?, field("l")?, field("a")?))
    }

    /// The CSS longhands GPUI's default style has, for values a class sets to the default.
    fn css_of_all(style: &Style) -> BTreeMap<&'static str, String> {
        css_of_against(style, &Style { display: gpui::Display::None, ..dummy() })
    }

    /// A style unequal to the default in every field `css_of` reads, so every field is reported.
    fn dummy() -> Style {
        let mut style = Style::default();
        style.position = Position::Absolute;
        style.inset = gpui::Edges::all(Length::Definite(DefiniteLength::Absolute(AbsoluteLength::Pixels(gpui::px(-1.)))));
        style.margin = style.inset;
        style.size = gpui::Size {
            width: Length::Definite(DefiniteLength::Fraction(0.123)),
            height: Length::Definite(DefiniteLength::Fraction(0.123)),
        };
        style.min_size = style.size;
        style.max_size = style.size;
        style.flex_basis = Length::Definite(DefiniteLength::Fraction(0.123));
        style.padding = gpui::Edges::all(DefiniteLength::Fraction(0.123));
        style.gap = gpui::Size { width: DefiniteLength::Fraction(0.123), height: DefiniteLength::Fraction(0.123) };
        style.border_widths = gpui::Edges::all(AbsoluteLength::Pixels(gpui::px(-1.)));
        let corner = AbsoluteLength::Pixels(gpui::px(-1.));
        style.corner_radii = gpui::Corners { top_left: corner, top_right: corner, bottom_right: corner, bottom_left: corner };
        style.flex_grow = -1.;
        style.flex_shrink = -1.;
        style.flex_direction = FlexDirection::ColumnReverse;
        style.flex_wrap = FlexWrap::WrapReverse;
        style.overflow = gpui::Point { x: Overflow::Clip, y: Overflow::Clip };
        style
    }

    /// The CSS longhands this style sets, beside the defaults.
    fn css_of(style: &Style) -> BTreeMap<&'static str, String> {
        css_of_against(style, &Style::default())
    }

    /// The CSS longhands where `style` differs from `default`.
    fn css_of_against(style: &Style, default: &Style) -> BTreeMap<&'static str, String> {
        let default = default.clone();
        let mut css = BTreeMap::new();
        let mut set = |prop: &'static str, value: String| {
            css.insert(prop, value);
        };
        if style.display != default.display {
            set(
                "display",
                match style.display {
                    Display::Block => "block",
                    Display::Flex => "flex",
                    Display::Grid => "grid",
                    Display::None => "none",
                }
                .into(),
            );
        }
        if style.position != default.position {
            set("position", if style.position == Position::Absolute { "absolute" } else { "relative" }.into());
        }
        for (prop, value, base) in [
            ("top", style.inset.top, default.inset.top),
            ("right", style.inset.right, default.inset.right),
            ("bottom", style.inset.bottom, default.inset.bottom),
            ("left", style.inset.left, default.inset.left),
            ("margin-top", style.margin.top, default.margin.top),
            ("margin-right", style.margin.right, default.margin.right),
            ("margin-bottom", style.margin.bottom, default.margin.bottom),
            ("margin-left", style.margin.left, default.margin.left),
            ("width", style.size.width, default.size.width),
            ("height", style.size.height, default.size.height),
            ("min-width", style.min_size.width, default.min_size.width),
            ("min-height", style.min_size.height, default.min_size.height),
            ("max-width", style.max_size.width, default.max_size.width),
            ("max-height", style.max_size.height, default.max_size.height),
            ("flex-basis", style.flex_basis, default.flex_basis),
        ] {
            if value != base {
                set(prop, length(value));
            }
        }
        for (prop, value, base) in [
            ("padding-top", style.padding.top, default.padding.top),
            ("padding-right", style.padding.right, default.padding.right),
            ("padding-bottom", style.padding.bottom, default.padding.bottom),
            ("padding-left", style.padding.left, default.padding.left),
            ("row-gap", style.gap.height, default.gap.height),
            ("column-gap", style.gap.width, default.gap.width),
        ] {
            if value != base {
                set(prop, definite(value));
            }
        }
        for (prop, value, base) in [
            ("border-top-width", style.border_widths.top, default.border_widths.top),
            ("border-right-width", style.border_widths.right, default.border_widths.right),
            ("border-bottom-width", style.border_widths.bottom, default.border_widths.bottom),
            ("border-left-width", style.border_widths.left, default.border_widths.left),
            ("border-top-left-radius", style.corner_radii.top_left, default.corner_radii.top_left),
            ("border-top-right-radius", style.corner_radii.top_right, default.corner_radii.top_right),
            ("border-bottom-right-radius", style.corner_radii.bottom_right, default.corner_radii.bottom_right),
            ("border-bottom-left-radius", style.corner_radii.bottom_left, default.corner_radii.bottom_left),
        ] {
            if value != base {
                set(prop, absolute(value));
            }
        }
        if style.flex_grow != default.flex_grow {
            set("flex-grow", num(style.flex_grow));
        }
        if style.flex_shrink != default.flex_shrink {
            set("flex-shrink", num(style.flex_shrink));
        }
        if style.flex_direction != default.flex_direction {
            set(
                "flex-direction",
                match style.flex_direction {
                    FlexDirection::Row => "row",
                    FlexDirection::Column => "column",
                    FlexDirection::RowReverse => "row-reverse",
                    FlexDirection::ColumnReverse => "column-reverse",
                }
                .into(),
            );
        }
        if style.flex_wrap != default.flex_wrap {
            set(
                "flex-wrap",
                match style.flex_wrap {
                    FlexWrap::NoWrap => "nowrap",
                    FlexWrap::Wrap => "wrap",
                    FlexWrap::WrapReverse => "wrap-reverse",
                }
                .into(),
            );
        }
        if let Some(align) = style.align_items {
            set(
                "align-items",
                match align {
                    AlignItems::Start | AlignItems::FlexStart => "flex-start",
                    AlignItems::End | AlignItems::FlexEnd => "flex-end",
                    AlignItems::Center => "center",
                    AlignItems::Baseline => "baseline",
                    AlignItems::Stretch => "stretch",
                }
                .into(),
            );
        }
        if let Some(align) = style.align_content {
            set(
                "align-content",
                match align {
                    AlignContent::Start | AlignContent::FlexStart => "flex-start",
                    AlignContent::End | AlignContent::FlexEnd => "flex-end",
                    AlignContent::Center => "center",
                    AlignContent::Stretch => "stretch",
                    AlignContent::SpaceBetween => "space-between",
                    AlignContent::SpaceEvenly => "space-evenly",
                    AlignContent::SpaceAround => "space-around",
                }
                .into(),
            );
        }
        if let Some(justify) = style.justify_content {
            set(
                "justify-content",
                match justify {
                    JustifyContent::Start | JustifyContent::FlexStart => "flex-start",
                    JustifyContent::End | JustifyContent::FlexEnd => "flex-end",
                    JustifyContent::Center => "center",
                    JustifyContent::Stretch => "stretch",
                    JustifyContent::SpaceBetween => "space-between",
                    JustifyContent::SpaceEvenly => "space-evenly",
                    JustifyContent::SpaceAround => "space-around",
                }
                .into(),
            );
        }
        let overflow = |o: Overflow| match o {
            Overflow::Visible => "visible",
            Overflow::Clip => "clip",
            Overflow::Hidden => "hidden",
            Overflow::Scroll => "auto",
        };
        if style.overflow.x != default.overflow.x {
            set("overflow-x", overflow(style.overflow.x).into());
        }
        if style.overflow.y != default.overflow.y {
            set("overflow-y", overflow(style.overflow.y).into());
        }
        if let Some(Fill::Color(background)) = &style.background {
            // GPUI keeps a background's fields private; its serialized form has them.
            let value = serde_json::to_value(background).unwrap();
            if value["tag"] == "Solid" {
                // The color serializes as `#rrggbbaa`.
                let hex = value["solid"].as_str().unwrap().trim_start_matches('#');
                let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
                set("background-color", format!("rgba({}, {}, {}, {})", byte(0), byte(2), byte(4), num(byte(6) as f32 / 255.)));
            } else {
                set("background-image", "linear-gradient".into());
            }
        }
        if let Some(color) = style.border_color {
            set("border-color", rgba(color));
        }
        // Shadows after the halo's and outline's slots, transparent ones dropped, as the
        // generator writes Tailwind's.
        if style.box_shadow != default.box_shadow {
            let list: Vec<String> = style
                .box_shadow
                .iter()
                .skip(2)
                .filter(|s| s.color.a > 0.)
                .map(|s| {
                    format!(
                        "{}{}px {}px {}px {}px {}",
                        if s.inset { "inset " } else { "" },
                        num(f32::from(s.offset.x)),
                        num(f32::from(s.offset.y)),
                        num(f32::from(s.blur_radius)),
                        num(f32::from(s.spread_radius)),
                        rgba(s.color)
                    )
                })
                .collect();
            set("box-shadow", if list.is_empty() { "none".into() } else { list.join("; ") });
        }
        if let Some(opacity) = style.opacity {
            set("opacity", num(opacity));
        }
        if let Some(color) = style.text.color {
            set("color", rgba(color));
        }
        if let Some(size) = style.text.font_size {
            set("font-size", absolute(size));
        }
        if let Some(height) = style.text.line_height {
            // With a font size set, a ratio is compared as the px height it gives, as Tailwind
            // writes a size's line height either way.
            let size = style.text.font_size.map(|size| match size {
                AbsoluteLength::Pixels(px) => f32::from(px),
                AbsoluteLength::Rems(rems) => rems.0 * 16.,
            });
            set(
                "line-height",
                match (height, size) {
                    (DefiniteLength::Fraction(ratio), Some(size)) => format!("{}px", num(ratio * size)),
                    (DefiniteLength::Fraction(ratio), None) => num(ratio),
                    (other, _) => definite(other),
                },
            );
        }
        if let Some(FontWeight(weight)) = style.text.font_weight {
            set("font-weight", num(weight));
        }
        if let Some(family) = &style.text.font_family {
            set("font-family", family.to_string());
        }
        if let Some(white_space) = style.text.white_space {
            set("white-space", if white_space == WhiteSpace::Nowrap { "nowrap" } else { "normal" }.into());
        }
        if style.text.text_overflow.is_some() {
            set("text-overflow", "ellipsis".into());
        }
        if let Some(cursor) = &style.mouse_cursor {
            use gpui::CursorStyle::*;
            set(
                "cursor",
                match cursor {
                    Arrow => "default",
                    PointingHand => "pointer",
                    OperationNotAllowed => "not-allowed",
                    IBeam => "text",
                    Crosshair => "crosshair",
                    ClosedHand => "grabbing",
                    OpenHand => "grab",
                    ResizeLeftRight => "ew-resize",
                    ResizeUpDown => "ns-resize",
                    ResizeColumn => "col-resize",
                    ResizeRow => "row-resize",
                    ContextualMenu => "context-menu",
                    IBeamCursorForVerticalLayout => "vertical-text",
                    DragLink => "alias",
                    DragCopy => "copy",
                    ResizeUp => "n-resize",
                    ResizeRight => "e-resize",
                    ResizeDown => "s-resize",
                    ResizeLeft => "w-resize",
                    ResizeUpRightDownLeft => "nesw-resize",
                    ResizeUpLeftDownRight => "nwse-resize",
                }
                .into(),
            );
        }
        if let Some(cols) = &style.grid_cols {
            // GPUI's GridTemplate keeps its fields private; its Debug form names the repeat count.
            let debug = format!("{cols:?}");
            let count: String = debug.split("repeat: ").nth(1).unwrap_or("").chars().take_while(char::is_ascii_digit).collect();
            set("grid-template-columns", format!("repeat({count}, minmax(0, 1fr))"));
        }
        css
    }

    /// Tailwind's shadow list with each `currentcolor` replaced by our entry's color, so the rest
    /// of each entry (offsets, blur, spread, inset) still compares.
    fn with_our_colors(theirs: &str, ours: &str) -> String {
        let ours: Vec<&str> = ours.split("; ").collect();
        theirs
            .split("; ")
            .enumerate()
            .map(|(i, entry)| match (entry.strip_suffix("currentcolor"), ours.get(i).and_then(|o| o.find("rgba").map(|at| &o[at..]))) {
                (Some(lengths), Some(color)) => format!("{lengths}{color}"),
                _ => entry.to_owned(),
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// Whether two normalized values are equal, allowing colors one 8-bit step apart, as
    /// Tailwind's output rounds alpha to a hex byte.
    fn same(ours: &str, theirs: &str) -> bool {
        if ours == theirs {
            return true;
        }
        // GPUI's 9999px radius is its infinity, and a theme's 9999px is as round.
        let huge = |s: &str| s == "infinity" || s.strip_suffix("px").and_then(|n| n.parse::<f32>().ok()).is_some_and(|n| n >= 9999.);
        if huge(ours) && huge(theirs) {
            return true;
        }
        // Shadow lists compare entry by entry, each entry's color within one 8-bit step.
        if ours.contains("; ") || theirs.contains("; ") || ours.contains("px rgba") {
            let a: Vec<&str> = ours.split("; ").collect();
            let b: Vec<&str> = theirs.split("; ").collect();
            return a.len() == b.len()
                && a.iter().zip(&b).all(|(x, y)| {
                    let (xl, xc) = x.split_at(x.find("rgba").unwrap_or(x.len()));
                    let (yl, yc) = y.split_at(y.find("rgba").unwrap_or(y.len()));
                    xl == yl && same(xc, yc)
                });
        }
        let channels =
            |s: &str| -> Option<Vec<f32>> { s.strip_prefix("rgba(")?.strip_suffix(')')?.split(", ").map(|c| c.parse().ok()).collect() };
        match (channels(ours), channels(theirs)) {
            (Some(a), Some(b)) => {
                // Two steps per channel: Tailwind writes mixed colors as rounded Oklab values.
                a[..3].iter().zip(&b[..3]).all(|(x, y)| (x - y).abs() <= 2.) && (a[3] - b[3]).abs() <= 1.5 / 255.
            }
            _ => false,
        }
    }

    /// Values GPUI can't express, by class and property, with the reason. Each is listed in the
    /// README's Differences from components.
    const KNOWN: &[(&str, &str, &str)] = &[
        ("inline-flex", "display", "GPUI has no inline layout, so inline-flex lays out as flex"),
        ("inline-block", "display", "GPUI has no inline layout, so inline-block lays out as block"),
        ("line-clamp-4", "display", "CSS clamps lines in a -webkit-box; GPUI clamps text in a block"),
        ("line-clamp-99", "display", "CSS clamps lines in a -webkit-box; GPUI clamps text in a block"),
        ("line-clamp-none", "display", "Tailwind resets CSS's -webkit-box line clamp; GPUI has no clamp to reset"),
        ("line-clamp-none", "overflow-x", "Tailwind resets CSS's -webkit-box line clamp; GPUI has no clamp to reset"),
        ("line-clamp-none", "overflow-y", "Tailwind resets CSS's -webkit-box line clamp; GPUI has no clamp to reset"),
        ("line-clamp-[123]", "display", "CSS clamps lines in a -webkit-box; GPUI clamps text in a block"),
        ("cursor-move", "cursor", "GPUI has no move cursor; its cursor_move shows the grabbing hand"),
        ("cursor-no-drop", "cursor", "GPUI has no no-drop cursor; its cursor_no_drop shows not-allowed"),
        ("overflow-scroll", "overflow-x", "GPUI has one scroll mode, which shows scrollbars as CSS auto does"),
        ("overflow-scroll", "overflow-y", "GPUI has one scroll mode, which shows scrollbars as CSS auto does"),
        ("overflow-x-scroll", "overflow-x", "GPUI has one scroll mode, which shows scrollbars as CSS auto does"),
        ("overflow-y-scroll", "overflow-y", "GPUI has one scroll mode, which shows scrollbars as CSS auto does"),
    ];

    /// How each class compares: properties that match, that differ, and that Tailwind sets but
    /// GPUI's style doesn't carry.
    #[derive(Default)]
    pub struct Report {
        matched: Vec<String>,
        known: Vec<String>,
        differ: Vec<String>,
        not_drawn: BTreeMap<String, Vec<String>>,
    }

    impl Report {
        pub fn check(&mut self, class: &str, test: &str, element: impl Styled, expected: &[(&str, &str)]) {
            let ours = css_of(&style_of(element));
            let defaults = css_of_all(&Style::default());
            for (prop, value) in expected {
                // A value equal to GPUI's default sets nothing, so compare it with the default.
                let got = ours.get(prop).or_else(|| defaults.get(prop));
                match got {
                    Some(got) if same(got, value) => self.matched.push(format!("`{class}` {prop}")),
                    Some(_) if KNOWN.iter().any(|(c, p, _)| *c == class && p == prop) => self.known.push(format!("`{class}` {prop}")),
                    // A shadow or ring with no color is drawn in currentColor in CSS; GPUI has no
                    // inherited text color there, so tw! draws it black.
                    Some(got) if value.contains("currentcolor") && same(got, &with_our_colors(value, got)) => {
                        self.known.push(format!("`{class}` {prop} (currentColor drawn black)"))
                    }
                    Some(got) => self.differ.push(format!("`{class}` ({test}): {prop} is {got}, Tailwind {value}")),
                    None => self.not_drawn.entry(prop.to_string()).or_default().push(format!("`{class}`")),
                }
            }
        }

        /// Writes target/tailwind-styles.md and fails on any property whose value differs.
        pub fn finish(self) {
            let mut out = format!("# Tailwind styles against tw!\n\nMatched properties: {}\n", self.matched.len());
            out.push_str(&format!("\n## Known differences ({})\n\n", self.known.len()));
            for (class, prop, reason) in KNOWN {
                out.push_str(&format!("- `{class}` {prop}: {reason}\n"));
            }
            out.push_str(&format!("\n## Differ ({})\n\n", self.differ.len()));
            for line in &self.differ {
                out.push_str(&format!("- {line}\n"));
            }
            out.push_str(&format!("\n## Set by Tailwind, not carried by GPUI's style ({} properties)\n\n", self.not_drawn.len()));
            for (prop, classes) in &self.not_drawn {
                out.push_str(&format!("- {prop}: {}\n", classes.join(", ")));
            }
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tailwind-styles.md");
            std::fs::write(path, out).unwrap();
            println!("matched {}, differ {}, not carried {}", self.matched.len(), self.differ.len(), self.not_drawn.len());
            assert!(self.differ.is_empty(), "{} properties differ from Tailwind; see target/tailwind-styles.md", self.differ.len());
        }
    }
}
