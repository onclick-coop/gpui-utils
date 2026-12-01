//! The tw parser's own cases, ported from Tailwind 4.3.3's tests.

/// Tailwind 4.3.3's `candidate.test.ts`, ported.
mod candidate {
    // Tailwind 4.3.3's `candidate.test.ts`, ported. Those tests check Tailwind's parse tree
    // for class strings, with toy utilities and variants registered per test; `tw!` builds no
    // such tree, so each case ports as the outcome it implies for the same class shape with
    // real utilities: accepted, rejected, or accepted by Tailwind but rejected here on purpose
    // (each of those is a group or pattern in docs/tailwind-unsupported.md).
    //
    // Cases about Tailwind's tree alone (the decoded arbitrary value, the `raw` field, how a
    // compound variant nests) have no counterpart beyond acceptance.

    use crate::tw::{self, tokens};

    fn theme() -> tokens::Theme {
        serde_json::from_value(serde_json::json!({
            "spacing": 4.0,
            "colors": { "red-500": [0.937, 0.267, 0.267, 1.0] },
            "breakpoints": { "lg": 1024.0 }
        }))
        .unwrap()
    }

    fn accepts(class: &str) -> bool {
        tokens::with_theme(theme(), std::path::PathBuf::new(), || tw::parse(class).is_ok())
    }

    /// Tailwind parses these, and so does `tw!`.
    #[test]
    fn accepted_like_tailwind() {
        for class in [
            // should parse a simple utility / that should be important / that can be negative
            "flex",
            "flex!",
            "!flex",
            "-translate-x-4",
            // should parse a simple utility with a variant
            "hover:flex",
            // should parse a utility with a modifier / an arbitrary modifier / that is important / and a variant
            "bg-red-500/50",
            "bg-red-500/[50%]",
            "bg-red-500/50!",
            "hover:bg-red-500/50",
            // should parse a utility with an arbitrary value / with a modifier / an arbitrary modifier / important
            "bg-[#0088cc]",
            "bg-[#0088cc]/50",
            "bg-[#0088cc]/[50%]",
            "bg-[#0088cc]!",
        ] {
            assert!(accepts(class), "tw! rejects `{class}`, which Tailwind parses");
        }
    }

    /// Tailwind rejects these, and so does `tw!`.
    #[test]
    fn rejected_like_tailwind() {
        for class in [
            // should skip unknown utilities / unknown variants
            "unknown-utility",
            "unknown-variant:flex",
            // should not parse a partial utility
            "flex-",
            // should not parse static utilities with a modifier / multiple modifiers
            "flex/foo",
            "flex/foo/bar",
            // should not parse functional utilities with multiple modifiers
            "bg-red-1/2/3",
            "bg-red-500/50/50",
            // should not parse a utility with an incomplete arbitrary value
            "bg-[#0088cc",
            // should not parse an arbitrary value with parens that does not start with --
            "bg-(my-color)",
            "bg-(color:my-color)",
            // should not parse an invalid arbitrary shorthand modifier / value
            "bg-red-500/()",
            "bg-red-500/(_--x)",
            "bg-red-500/(--x:{foo:bar})",
            "bg-()",
            "bg-(_--x)",
            "bg-(--x:{foo:bar})",
            // should not parse a utility with an implicit invalid variable as the modifier
            "bg-red-500/(value)",
            // should not parse a partial variant
            "open-:flex",
            // should skip arbitrary properties that start with an uppercase letter / have no value
            "[Color:red]",
            "[color]",
            // should not parse compound group with a non-compoundable variant
            "group-*:flex",
            // empty data types are invalid
            "bg-[:foo]",
            // important marks on both ends, or alone
            "!flex!",
            "!",
        ] {
            assert!(!accepts(class), "tw! accepts `{class}`, which Tailwind rejects");
        }
    }

    /// Tailwind parses these; `tw!` rejects them, as docs/tailwind-unsupported.md lists.
    #[test]
    fn rejected_on_purpose() {
        for class in [
            // Stacked variants must all hold at once (should parse a simple utility with stacked variants).
            "focus:hover:flex",
            "lg:hover:flex",
            "hover:focus-visible:flex",
            // Arbitrary, parameterized, compound, @media, and @container variants.
            "[&_p]:flex",
            "supports-(--test):flex",
            "data-[disabled]:flex",
            "group-[&_p]/parent-name:flex",
            "group-aria-[disabled]/parent-name:flex",
            "[@media(width>=123px)]:flex",
            "@lg:flex",
            "@lg/name:flex",
            // Runtime CSS variables in values and modifiers.
            "bg-(--my-color)",
            "bg-[var(--value)]",
            "bg-[color:var(--value)]",
            "bg-red-500/[var(--value)]",
            "bg-red-500/(--value)",
            // Arbitrary properties.
            "[color:red]",
            "[color:red]/50",
            "hover:[color:red]",
            // A prefix (should parse candidates with a prefix).
            "tw:hover:flex",
        ] {
            assert!(!accepts(class), "tw! accepts `{class}`; if that's now supported, move it and update docs/tailwind-unsupported.md");
        }
    }
}

/// Tailwind 4.3.3's `css-functions.test.ts`, ported where a function appears in a class.
mod css_function {
    // Tailwind 4.3.3's `css-functions.test.ts`, ported where a function appears in a class.
    // The file mostly tests `--alpha()`, `--spacing()`, `--theme()`, and `theme()` inside CSS
    // declarations, at-rules, plugins, and config files, which `tw!` never sees; in classes
    // they reach it through arbitrary values, which these cases cover.

    use crate::tw::{self, tokens};

    fn theme(spacing: bool) -> tokens::Theme {
        let mut theme = serde_json::json!({
            "vars": { "radius-sm": "2rem", "breakpoint-sm": "40rem", "color-red-500": "#f00" },
            "breakpoints": { "sm": 640.0 }
        });
        if spacing {
            theme["spacing"] = serde_json::json!(4.0);
        }
        serde_json::from_value(theme).unwrap()
    }

    fn base(class: &str, spacing: bool) -> Option<Vec<String>> {
        tokens::with_theme(theme(spacing), std::path::PathBuf::new(), || {
            tw::parse(class).ok().map(|styles| styles.base.iter().map(|t| t.to_string().replace(' ', "")).collect())
        })
    }

    /// in candidates: values that don't exist don't produce candidates.
    #[test]
    fn theme_function_in_values() {
        let calls = base("rounded-[theme(--radius-sm)]", true).expect("theme(--radius-sm) resolves");
        assert!(calls.iter().any(|c| c.contains("px(32f32)")), "2rem is 32px: {calls:?}");
        assert!(base("rounded-[--theme(--radius-sm)]", true).is_some());
        assert!(base("rounded-[theme(i.do.not.exist)]", true).is_none());
        assert!(base("rounded-[theme(--i-do-not-exist)]", true).is_none());
    }

    /// --spacing(…): a multiple of --spacing, which must exist, taking a single value.
    #[test]
    fn spacing_function_in_values() {
        let calls = base("m-[--spacing(4)]", true).expect("--spacing(4) resolves");
        assert!(calls.iter().any(|c| c.contains("px(16f32)")), "4 steps of 4px: {calls:?}");
        let zero = base("m-[--spacing(0)]", true).expect("--spacing(0) resolves");
        assert!(zero.iter().any(|c| c.contains("px(0f32)")), "{zero:?}");
        // relies on --spacing to be defined
        assert!(base("m-[--spacing(4)]", false).is_none());
        // requires a single value, and doesn't take several arguments
        assert!(base("m-[--spacing()]", true).is_none());
        assert!(base("m-[--spacing(4,8)]", true).is_none());
    }

    /// in candidates: sm:[--color:theme(...)] sets an arbitrary property, which tw! rejects
    /// on purpose (docs/tailwind-unsupported.md).
    #[test]
    fn theme_function_in_arbitrary_properties() {
        assert!(base("sm:[--color:theme(colors.red[500])]", true).is_none());
    }
}

/// The classes 0.2.0 adds: `aspect-*`, `focus:`, `group` with `group-hover:`, and the
/// `scrollbar-*` widths.
mod added_in_0_2 {
    use crate::tw::{self, parts_tokens, tokens};

    fn theme() -> tokens::Theme {
        serde_json::from_value(serde_json::json!({
            "spacing": 4.0,
            "colors": { "red-500": [0.937, 0.267, 0.267, 1.0] }
        }))
        .unwrap()
    }

    fn parse(class: &str) -> Option<tw::Styles> {
        tokens::with_theme(theme(), std::path::PathBuf::new(), || tw::parse(class).ok())
    }

    fn flat(calls: &[proc_macro2::TokenStream]) -> String {
        calls.iter().map(|c| c.to_string().replace(' ', "")).collect()
    }

    #[test]
    fn aspect_ratios() {
        for (class, call) in [
            ("aspect-square", ".aspect_ratio(1f32)"),
            ("aspect-video", ".aspect_ratio(1.7777778f32)"),
            ("aspect-4/3", ".aspect_ratio(1.3333334f32)"),
            ("aspect-[4/3]", ".aspect_ratio(1.3333334f32)"),
            ("aspect-[1.5]", ".aspect_ratio(1.5f32)"),
            ("aspect-auto", ".tw_aspect_auto()"),
        ] {
            let styles = parse(class).unwrap_or_else(|| panic!("{class} parses"));
            assert_eq!(flat(&styles.base), call, "{class}");
        }
        for class in [
            "aspect-0/1",
            "aspect-1.5/1",
            "aspect-1.5",
            "aspect-[x]",
            "aspect-",
            "aspect-[NaN]",
            "aspect-[inf]",
            "aspect-[1e30/1e-30]",
            "aspect-[1e-30/1e30]",
        ] {
            assert!(parse(class).is_none(), "{class} is rejected");
        }
    }

    #[test]
    fn focus_variant() {
        let styles = parse("focus:bg-red-500 focus:ring-2").expect("focus: parses");
        assert!(styles.base.is_empty() && styles.hover.is_empty() && styles.focus_visible.is_empty());
        assert!(flat(&styles.focus).contains(".bg("), "{}", flat(&styles.focus));
        assert!(flat(&styles.focus).contains("tw_shadows"), "a focused ring joins the focus styles");
        assert!(parse("focus:from-red-500").is_none(), "a gradient stop has no focus state");
        assert!(parse("focus:hover:flex").is_none(), "stacked variants stay unsupported");
    }

    #[test]
    fn groups_and_group_hover() {
        let styles = parse("group group-hover:bg-red-500").expect("group and group-hover: parse");
        assert_eq!(styles.group.as_deref(), Some("group"));
        let (name, calls) = styles.group_hover.as_ref().unwrap();
        assert_eq!(name, "group");
        assert!(flat(calls).contains(".bg("));
        let named = parse("group/card group-hover/card:flex").expect("named groups parse");
        assert_eq!(named.group.as_deref(), Some("card"));
        assert_eq!(named.group_hover.as_ref().unwrap().0, "card");
        // GPUI keeps one group-hover style per element, so every group-hover: class lands in it.
        let merged = parse("group-hover:bg-red-500 group-hover:opacity-50").expect("two group-hover: classes merge");
        let calls = flat(&merged.group_hover.as_ref().unwrap().1);
        assert!(calls.contains(".bg(") && calls.contains(".opacity("), "{calls}");
        assert!(parse("group group").is_some(), "the same group twice is one group");
        for class in [
            "group/",
            "group-hover/:flex",
            "hover:group",
            "group-hover:hover:flex",
            "group-hover:from-red-500",
            "group-focus:flex",
            "peer-hover:flex",
            "group/a group/b",
            "group-hover/a:flex group-hover/b:flex",
        ] {
            assert!(parse(class).is_none(), "{class} is rejected");
        }
    }

    #[test]
    fn groups_need_an_element() {
        let styles = parse("group-hover:flex").unwrap();
        assert!(parts_tokens(&styles).to_string().contains("compile_error"), "cva! and tw_class! reject group-hover:");
        let plain = parse("flex focus:flex").unwrap();
        assert!(!parts_tokens(&plain).to_string().contains("compile_error"));
    }

    #[test]
    fn scrollbar_widths() {
        for (class, width) in [("scrollbar-none", "px(0.)"), ("scrollbar-thin", "px(11.)"), ("scrollbar-auto", "px(15.)")] {
            let styles = parse(class).unwrap_or_else(|| panic!("{class} parses"));
            assert!(
                flat(&styles.base).contains(&format!(".scrollbar_width(::gpui_utils::gpui::{width})")),
                "{class}: {}",
                flat(&styles.base)
            );
        }
        assert!(parse("scrollbar-gutter-stable").is_none(), "GPUI has no gutter to style");
    }
}
