//! Stress-test fixtures for `cva!`: every feature, then edge cases, each checked against
//! class-variance-authority 0.7.1 run with node on the same config and props.
//! Tests marked `#[ignore = "bug: ..."]` record a mismatch with the original.

#![allow(dead_code, unused_imports, clippy::all)]

use gpui_utils::cva::{Prop, cva};

fn join(classes: Vec<&'static str>) -> String {
    classes.join(" ")
}

// ---- base ----------------------------------------------------------------

cva! { pub mod base_string { base: ["a b"] } }
cva! { pub mod base_array { base: ["a", "b"], } }
cva! { pub mod base_empty { base: [] } }
cva! { pub mod base_missing { } }
cva! { pub mod base_empty_strings { base: ["a", "", "b"] } }
cva! { pub mod base_whitespace { base: ["  a  ", "b"] } }
cva! { pub mod whitespace2 { base: ["a\tb", "c\n"], variants: { s: { x: [" y "] } } } }
cva! { pub mod empty_string_variant { base: ["a"], variants: { s: { x: ["", "p", ""] } } } }

#[test]
fn base_as_one_string() {
    // JS cva("a b")() => "a b"
    assert_eq!(join(base_string::classes(&Default::default())), "a b");
    let props = base_string::Props { class: vec!["c"], class_name: vec!["d"] };
    assert_eq!(join(base_string::classes(&props)), "a b c d");
}

#[test]
fn base_as_array() {
    let props = base_array::Props { class: vec!["c"], class_name: vec!["d"] };
    assert_eq!(join(base_array::classes(&props)), "a b c d");
    assert_eq!(base_array::BASE, &["a", "b"]);
}

#[test]
fn base_empty_and_missing() {
    assert_eq!(join(base_empty::classes(&Default::default())), "");
    let props = base_empty::Props { class: vec![], class_name: vec!["x"] };
    assert_eq!(join(base_empty::classes(&props)), "x");
    assert_eq!(join(base_missing::classes(&Default::default())), "");
}

#[test]
fn whitespace_is_kept_inside_strings() {
    // JS: "  a   b" and "a\tb c\n  y " (clsx doesn't trim)
    assert_eq!(join(base_whitespace::classes(&Default::default())), "  a   b");
    let props = whitespace2::Props { s: Prop::Is(whitespace2::S::X), ..Default::default() };
    assert_eq!(join(whitespace2::classes(&props)), "a\tb c\n  y ");
}

#[test]
fn empty_strings_are_dropped_in_base() {
    assert_eq!(join(base_empty_strings::classes(&Default::default())), "a b");
}

#[test]
fn empty_strings_are_dropped_in_variants_and_props() {
    let props = empty_string_variant::Props { s: Prop::Is(empty_string_variant::S::X), class: vec![""], ..Default::default() };
    assert_eq!(join(empty_string_variant::classes(&props)), "a p");
}

// ---- duplicates and ordering ----------------------------------------------

cva! {
    pub mod dups {
        base: ["a", "a"],
        variants: { s: { x: ["a", "b"] } },
        compound_variants: [{ conditions: { s: x }, class: ["a"], class_name: ["a"] }],
    }
}
cva! { pub mod order { base: ["b"], variants: { z: { a: ["z"] }, a: { a: ["a"] } } } }

#[test]
fn duplicate_classes_are_kept() {
    // JS => "a a a b a a a a"
    let props = dups::Props { s: Prop::Is(dups::S::X), class: vec!["a"], class_name: vec!["a"] };
    assert_eq!(join(dups::classes(&props)), "a a a b a a a a");
}

#[test]
fn variants_resolve_in_declaration_order() {
    // JS => "b z a", regardless of prop order
    let props = order::Props { a: Prop::Is(order::A::A), z: Prop::Is(order::Z::A), ..Default::default() };
    assert_eq!(join(order::classes(&props)), "b z a");
}

// ---- numeric keys ----------------------------------------------------------

cva! {
    pub mod num {
        base: ["n"],
        variants: { m: { 0: ["m-0"], 1: ["m-1"], 10: ["m-10"] } },
        default_variants: { m: 0 },
    }
}

#[test]
fn numeric_keys() {
    assert_eq!(join(num::classes(&Default::default())), "n m-0");
    let p = |m| num::Props { m, ..Default::default() };
    assert_eq!(join(num::classes(&p(Prop::Is(num::M::V10)))), "n m-10");
    assert_eq!(join(num::classes(&p(Prop::Is(num::M::V1)))), "n m-1");
    assert_eq!(join(num::classes(&p(Prop::Null))), "n");
    assert_eq!(num::M::ALL, &[num::M::V0, num::M::V1, num::M::V10]);
    assert_eq!(num::M::V10.key(), "10");
    assert_eq!(num::M::V1.classes(), &["m-1"]);
}

// ---- bool keys -------------------------------------------------------------

cva! { pub mod b { variants: { d: { true: ["t"], false: ["f"] } }, default_variants: { d: false } } }
cva! { pub mod b_only_true { variants: { d: { true: ["t"] } } } }
cva! { pub mod b_only_false { variants: { d: { false: ["f"] } } } }
cva! { pub mod b_default_true { variants: { d: { true: ["t"], false: ["f"] } }, default_variants: { d: true } } }
cva! { pub mod b_string_keys { variants: { d: { "true": ["t"], "false": ["f"] } } } }
cva! { pub mod b_mixed { variants: { s: { true: ["t"], false: ["f"], maybe: ["m"] } } } }

#[test]
fn bool_variants() {
    let p = |d| b::Props { d, ..Default::default() };
    assert_eq!(join(b::classes(&p(Prop::Unset))), "f");
    assert_eq!(join(b::classes(&p(Prop::Is(true)))), "t");
    assert_eq!(join(b::classes(&p(Prop::Null))), "");
    assert_eq!(join(b::classes(&p(true.into()))), "t");
}

#[test]
fn bool_with_one_key() {
    let p = |d| b_only_true::Props { d, ..Default::default() };
    assert_eq!(join(b_only_true::classes(&p(Prop::Is(false)))), "");
    assert_eq!(join(b_only_true::classes(&p(Prop::Is(true)))), "t");
    assert_eq!(join(b_only_true::classes(&p(Prop::Unset))), "");
    let p = |d| b_only_false::Props { d, ..Default::default() };
    assert_eq!(join(b_only_false::classes(&p(Prop::Unset))), "");
    assert_eq!(join(b_only_false::classes(&p(Prop::Is(false)))), "f");
}

#[test]
fn bool_default_true_overridden_by_false() {
    let p = |d| b_default_true::Props { d, ..Default::default() };
    assert_eq!(join(b_default_true::classes(&p(Prop::Is(false)))), "f");
    assert_eq!(join(b_default_true::classes(&p(Prop::Unset))), "t");
}

#[test]
fn bool_keys_written_as_strings() {
    let props = b_string_keys::Props { d: Prop::Is(true), ..Default::default() };
    assert_eq!(join(b_string_keys::classes(&props)), "t");
}

#[test]
fn bool_keys_mixed_with_others_make_an_enum() {
    let p = |s| b_mixed::Props { s: Prop::Is(s), ..Default::default() };
    assert_eq!(join(b_mixed::classes(&p(b_mixed::S::True))), "t");
    assert_eq!(join(b_mixed::classes(&p(b_mixed::S::Maybe))), "m");
    assert_eq!(b_mixed::S::False.key(), "false");
}

// ---- unusual keys ----------------------------------------------------------

cva! {
    pub mod keys {
        variants: {
            k: { "ghost-rose": ["gr"], "a.b": ["ab"], "x_y": ["xy"], "Upper": ["up"], "é": ["e"], "1a": ["1a"], "-lead": ["lead"], 0x10: ["hex"], match: ["kw"] },
        },
        default_variants: { k: "ghost-rose" },
    }
}

#[test]
fn unusual_keys_camel_case() {
    use keys::K;
    let names = [
        (K::GhostRose, "ghost-rose"),
        (K::AB, "a.b"),
        (K::XY, "x_y"),
        (K::Upper, "Upper"),
        (K::É, "é"),
        (K::V1a, "1a"),
        (K::Lead, "-lead"),
        (K::V16, "16"),
    ];
    for (k, key) in names {
        assert_eq!(k.key(), key);
    }
    assert_eq!(join(keys::classes(&Default::default())), "gr");
    // JS: { 0x10: [...] } has the key "16", so k: 16 selects it
    assert_eq!(join(keys::classes(&keys::Props { k: Prop::Is(K::V16), ..Default::default() })), "hex");
    assert_eq!(K::ALL.len(), 9);
}

#[test]
fn keyword_keys() {
    use keys::K;
    // A keyword key parses as an identifier (parse_any); a raw `r#type` panics (see src/cva.ui/fixtures/).
    assert_eq!(K::Match.key(), "match");
}

// ---- empty lists and empty options ----------------------------------------

cva! { pub mod empty_options { base: ["b"], variants: { s: {} } } }
cva! {
    pub mod empty_lists {
        base: ["b"],
        variants: { s: { x: [] } },
        compound_variants: [{ conditions: { s: x }, class: [], class_name: [] }],
    }
}

#[test]
fn variant_with_no_options() {
    // JS => "b". A variant with no options becomes `Prop<bool>`, since every (no) key is true/false.
    assert_eq!(join(empty_options::classes(&Default::default())), "b");
    let props = empty_options::Props { s: Prop::Is(true), ..Default::default() };
    assert_eq!(join(empty_options::classes(&props)), "b");
}

#[test]
fn empty_class_lists() {
    let props = empty_lists::Props { s: Prop::Is(empty_lists::S::X), ..Default::default() };
    assert_eq!(join(empty_lists::classes(&props)), "b");
}

// ---- defaults ----------------------------------------------------------------

cva! { pub mod string_key_default { variants: { s: { "sm": ["a"] } }, default_variants: { s: "sm" } } }
cva! { pub mod absent_default { base: ["base"], variants: { s: { a: ["sa"] } }, default_variants: { ghost: x } } }
cva! { pub mod dup_default { variants: { s: { a: ["sa"], b: ["sb"] } }, default_variants: { s: a, s: b } } }

#[test]
fn default_written_as_string() {
    assert_eq!(join(string_key_default::classes(&Default::default())), "a");
}

#[test]
fn default_for_absent_variant_is_ignored() {
    // JS => "base"
    assert_eq!(join(absent_default::classes(&Default::default())), "base");
}

#[test]
fn duplicate_default_last_wins() {
    assert_eq!(join(dup_default::classes(&Default::default())), "sb");
}

// ---- compound variants -----------------------------------------------------

cva! {
    pub mod cv {
        base: ["base"],
        variants: {
            intent: { primary: ["ip"], secondary: ["is"], danger: ["id"] },
            size: { sm: ["ss"], md: ["sm2"], lg: ["sl"] },
            disabled: { true: ["dt"], false: ["df"] },
            m: { 0: ["m0"], 1: ["m1"] },
        },
        default_variants: { intent: primary, size: md, disabled: false, m: 0 },
        compound_variants: [
            { conditions: { intent: primary }, class: ["c1"] },
            { conditions: { intent: [primary, danger], size: md }, class: ["c2a", "c2b"], class_name: ["c2n"] },
            { conditions: { disabled: true }, class_name: ["c3"] },
            { conditions: { m: 0, disabled: false }, class: ["c4"] },
            { conditions: { m: [1], size: [sm, lg] }, class: ["c5"] },
            { conditions: {}, class: ["c6"], class_name: ["c6n"] },
            { class: ["c7"] },
            { conditions: { intent: secondary, disabled: [true, false] }, class: ["c8"] },
        ],
    }
}

fn cvp() -> cv::Props {
    Default::default()
}

#[test]
fn compounds_against_defaults() {
    // JS (with c7, a compound with no conditions, added) => "base ip sm2 df m0 c1 c2a c2b c2n c4 c6 c6n c7"
    assert_eq!(join(cv::classes(&cvp())), "base ip sm2 df m0 c1 c2a c2b c2n c4 c6 c6n c7");
}

#[test]
fn compound_any_of_with_default() {
    let props = cv::Props { intent: Prop::Is(cv::Intent::Danger), ..cvp() };
    assert_eq!(join(cv::classes(&props)), "base id sm2 df m0 c2a c2b c2n c4 c6 c6n c7");
}

#[test]
fn compound_bool_and_class_props() {
    let props = cv::Props { disabled: Prop::Is(true), class: vec!["pc"], class_name: vec!["pn"], ..cvp() };
    assert_eq!(join(cv::classes(&props)), "base ip sm2 dt m0 c1 c2a c2b c2n c3 c6 c6n c7 pc pn");
}

#[test]
fn compound_numeric_any_of() {
    let props = cv::Props { m: Prop::Is(cv::M::V1), size: Prop::Is(cv::Size::Lg), ..cvp() };
    assert_eq!(join(cv::classes(&props)), "base ip sl df m1 c1 c5 c6 c6n c7");
}

#[test]
fn compound_bool_any_of() {
    let props = cv::Props { intent: Prop::Is(cv::Intent::Secondary), ..cvp() };
    assert_eq!(join(cv::classes(&props)), "base is sm2 df m0 c4 c6 c6n c7 c8");
}

#[test]
fn null_turns_off_variants_and_their_defaults_in_compounds() {
    let props = cv::Props { intent: Prop::Null, size: Prop::Null, disabled: Prop::Null, m: Prop::Null, ..cvp() };
    assert_eq!(join(cv::classes(&props)), "base c6 c6n c7");
    let props = cv::Props { intent: Prop::Null, ..cvp() };
    assert_eq!(join(cv::classes(&props)), "base sm2 df m0 c4 c6 c6n c7");
}

cva! { pub mod empty_variants_compound { base: ["b"], variants: {}, compound_variants: [{ class: ["always"] }] } }
cva! { pub mod no_variants_compound { base: ["b"], compound_variants: [{ conditions: { nope: x }, class: ["never"] }] } }
cva! {
    pub mod dup_cond {
        variants: { s: { a: ["sa"], b: ["sb"] } },
        compound_variants: [{ conditions: { s: a, s: b }, class: ["c"] }],
    }
}

#[test]
fn empty_variants_still_apply_compounds() {
    assert_eq!(join(empty_variants_compound::classes(&Default::default())), "b always");
}

#[test]
fn no_variants_ignores_compounds() {
    // JS => "b c"; the compound names a variant that doesn't exist, which cva! doesn't check here
    let props = no_variants_compound::Props { class: vec!["c"], class_name: vec![] };
    assert_eq!(join(no_variants_compound::classes(&props)), "b c");
}

#[test]
fn duplicate_condition_last_wins() {
    let props = dup_cond::Props { s: Prop::Is(dup_cond::S::B), ..Default::default() };
    assert_eq!(join(dup_cond::classes(&props)), "sb c");
}

#[test]
fn duplicate_condition_first_value() {
    // JS => "sa"
    let props = dup_cond::Props { s: Prop::Is(dup_cond::S::A), ..Default::default() };
    assert_eq!(join(dup_cond::classes(&props)), "sa");
}

// ---- many variants ---------------------------------------------------------

cva! {
    pub mod many {
        base: ["base"],
        variants: {
            v0: { o0: ["v0-o0"], o1: ["v0-o1"], o2: ["v0-o2"], o3: ["v0-o3"], o4: ["v0-o4"], o5: ["v0-o5"], o6: ["v0-o6"], o7: ["v0-o7"] },
            v1: { o0: ["v1-o0"], o1: ["v1-o1"], o2: ["v1-o2"], o3: ["v1-o3"], o4: ["v1-o4"], o5: ["v1-o5"], o6: ["v1-o6"], o7: ["v1-o7"] },
            v2: { o0: ["v2-o0"], o1: ["v2-o1"], o2: ["v2-o2"], o3: ["v2-o3"], o4: ["v2-o4"], o5: ["v2-o5"], o6: ["v2-o6"], o7: ["v2-o7"] },
            v3: { o0: ["v3-o0"], o1: ["v3-o1"], o2: ["v3-o2"], o3: ["v3-o3"], o4: ["v3-o4"], o5: ["v3-o5"], o6: ["v3-o6"], o7: ["v3-o7"] },
            v4: { o0: ["v4-o0"], o1: ["v4-o1"], o2: ["v4-o2"], o3: ["v4-o3"], o4: ["v4-o4"], o5: ["v4-o5"], o6: ["v4-o6"], o7: ["v4-o7"] },
            v5: { o0: ["v5-o0"], o1: ["v5-o1"], o2: ["v5-o2"], o3: ["v5-o3"], o4: ["v5-o4"], o5: ["v5-o5"], o6: ["v5-o6"], o7: ["v5-o7"] },
            v6: { o0: ["v6-o0"], o1: ["v6-o1"], o2: ["v6-o2"], o3: ["v6-o3"], o4: ["v6-o4"], o5: ["v6-o5"], o6: ["v6-o6"], o7: ["v6-o7"] },
            v7: { o0: ["v7-o0"], o1: ["v7-o1"], o2: ["v7-o2"], o3: ["v7-o3"], o4: ["v7-o4"], o5: ["v7-o5"], o6: ["v7-o6"], o7: ["v7-o7"] },
            v8: { o0: ["v8-o0"], o1: ["v8-o1"], o2: ["v8-o2"], o3: ["v8-o3"], o4: ["v8-o4"], o5: ["v8-o5"], o6: ["v8-o6"], o7: ["v8-o7"] },
            v9: { o0: ["v9-o0"], o1: ["v9-o1"], o2: ["v9-o2"], o3: ["v9-o3"], o4: ["v9-o4"], o5: ["v9-o5"], o6: ["v9-o6"], o7: ["v9-o7"] },
            v10: { o0: ["v10-o0"], o1: ["v10-o1"], o2: ["v10-o2"], o3: ["v10-o3"], o4: ["v10-o4"], o5: ["v10-o5"], o6: ["v10-o6"], o7: ["v10-o7"] },
            v11: { o0: ["v11-o0"], o1: ["v11-o1"], o2: ["v11-o2"], o3: ["v11-o3"], o4: ["v11-o4"], o5: ["v11-o5"], o6: ["v11-o6"], o7: ["v11-o7"] },
            v12: { o0: ["v12-o0"], o1: ["v12-o1"], o2: ["v12-o2"], o3: ["v12-o3"], o4: ["v12-o4"], o5: ["v12-o5"], o6: ["v12-o6"], o7: ["v12-o7"] },
            v13: { o0: ["v13-o0"], o1: ["v13-o1"], o2: ["v13-o2"], o3: ["v13-o3"], o4: ["v13-o4"], o5: ["v13-o5"], o6: ["v13-o6"], o7: ["v13-o7"] },
            v14: { o0: ["v14-o0"], o1: ["v14-o1"], o2: ["v14-o2"], o3: ["v14-o3"], o4: ["v14-o4"], o5: ["v14-o5"], o6: ["v14-o6"], o7: ["v14-o7"] },
            v15: { o0: ["v15-o0"], o1: ["v15-o1"], o2: ["v15-o2"], o3: ["v15-o3"], o4: ["v15-o4"], o5: ["v15-o5"], o6: ["v15-o6"], o7: ["v15-o7"] },
            v16: { o0: ["v16-o0"], o1: ["v16-o1"], o2: ["v16-o2"], o3: ["v16-o3"], o4: ["v16-o4"], o5: ["v16-o5"], o6: ["v16-o6"], o7: ["v16-o7"] },
            v17: { o0: ["v17-o0"], o1: ["v17-o1"], o2: ["v17-o2"], o3: ["v17-o3"], o4: ["v17-o4"], o5: ["v17-o5"], o6: ["v17-o6"], o7: ["v17-o7"] },
            v18: { o0: ["v18-o0"], o1: ["v18-o1"], o2: ["v18-o2"], o3: ["v18-o3"], o4: ["v18-o4"], o5: ["v18-o5"], o6: ["v18-o6"], o7: ["v18-o7"] },
            v19: { o0: ["v19-o0"], o1: ["v19-o1"], o2: ["v19-o2"], o3: ["v19-o3"], o4: ["v19-o4"], o5: ["v19-o5"], o6: ["v19-o6"], o7: ["v19-o7"] },
            v20: { o0: ["v20-o0"], o1: ["v20-o1"], o2: ["v20-o2"], o3: ["v20-o3"], o4: ["v20-o4"], o5: ["v20-o5"], o6: ["v20-o6"], o7: ["v20-o7"] },
            v21: { o0: ["v21-o0"], o1: ["v21-o1"], o2: ["v21-o2"], o3: ["v21-o3"], o4: ["v21-o4"], o5: ["v21-o5"], o6: ["v21-o6"], o7: ["v21-o7"] },
            v22: { o0: ["v22-o0"], o1: ["v22-o1"], o2: ["v22-o2"], o3: ["v22-o3"], o4: ["v22-o4"], o5: ["v22-o5"], o6: ["v22-o6"], o7: ["v22-o7"] },
            v23: { o0: ["v23-o0"], o1: ["v23-o1"], o2: ["v23-o2"], o3: ["v23-o3"], o4: ["v23-o4"], o5: ["v23-o5"], o6: ["v23-o6"], o7: ["v23-o7"] },
            v24: { o0: ["v24-o0"], o1: ["v24-o1"], o2: ["v24-o2"], o3: ["v24-o3"], o4: ["v24-o4"], o5: ["v24-o5"], o6: ["v24-o6"], o7: ["v24-o7"] },
            v25: { o0: ["v25-o0"], o1: ["v25-o1"], o2: ["v25-o2"], o3: ["v25-o3"], o4: ["v25-o4"], o5: ["v25-o5"], o6: ["v25-o6"], o7: ["v25-o7"] },
        },
        default_variants: { v0: o0, v1: o1, v2: o2, v3: o3, v4: o4, v5: o5, v6: o6, v7: o7, v8: o0, v9: o1, v10: o2, v11: o3, v12: o4, v13: o5, v14: o6, v15: o7, v16: o0, v17: o1, v18: o2, v19: o3, v20: o4, v21: o5, v22: o6, v23: o7, v24: o0, v25: o1 },
        compound_variants: [{ conditions: { v0: o0, v25: o1 }, class: ["many-c"] }],
    }
}

#[test]
fn many_variants_defaults() {
    assert_eq!(
        join(many::classes(&Default::default())),
        "base v0-o0 v1-o1 v2-o2 v3-o3 v4-o4 v5-o5 v6-o6 v7-o7 v8-o0 v9-o1 v10-o2 v11-o3 v12-o4 v13-o5 v14-o6 v15-o7 v16-o0 v17-o1 v18-o2 v19-o3 v20-o4 v21-o5 v22-o6 v23-o7 v24-o0 v25-o1 many-c"
    );
}

#[test]
fn many_variants_some_set() {
    let props = many::Props { v3: Prop::Is(many::V3::O7), v25: Prop::Null, v10: Prop::Is(many::V10::O0), ..Default::default() };
    assert_eq!(
        join(many::classes(&props)),
        "base v0-o0 v1-o1 v2-o2 v3-o7 v4-o4 v5-o5 v6-o6 v7-o7 v8-o0 v9-o1 v10-o0 v11-o3 v12-o4 v13-o5 v14-o6 v15-o7 v16-o0 v17-o1 v18-o2 v19-o3 v20-o4 v21-o5 v22-o6 v23-o7 v24-o0"
    );
}

// ---- visibility, scope, and the caller's names ------------------------------

mod scoped {
    use gpui_utils::cva::cva;
    // The caller's own `Size` and `Props` are shadowed inside the module, not clashed with.
    pub struct Size;
    pub struct Props;
    pub fn classes() {}
    cva! { pub mod public_one { base: ["p"], variants: { size: { sm: ["s"] } } } }
    cva! { mod private_one { base: ["q"] } }
    cva! { pub(crate) mod crate_one { base: ["r"] } }
    cva! { pub(super) mod super_one { base: ["s"] } }
    pub fn private_classes() -> String {
        private_one::classes(&Default::default()).join(" ")
    }
}

mod imports_prop {
    // A caller that imports Prop itself, under its own name and an alias.
    use gpui_utils::cva::{Prop, Prop as P, cva};
    cva! { pub mod with_prop { variants: { s: { a: ["sa"] } } } }
    pub fn run() -> String {
        let a: Prop<with_prop::S> = P::Is(with_prop::S::A);
        with_prop::classes(&with_prop::Props { s: a, ..Default::default() }).join(" ")
    }
}

#[test]
fn visibility_and_other_modules() {
    let props = scoped::public_one::Props { size: Prop::Is(scoped::public_one::Size::Sm), ..Default::default() };
    assert_eq!(join(scoped::public_one::classes(&props)), "p s");
    assert_eq!(scoped::private_classes(), "q");
    assert_eq!(join(scoped::crate_one::classes(&Default::default())), "r");
    assert_eq!(join(scoped::super_one::classes(&Default::default())), "s");
    assert_eq!(imports_prop::run(), "sa");
}

#[test]
fn cva_inside_a_function() {
    cva! { mod local { base: ["l"], variants: { s: { a: ["sa"] } }, default_variants: { s: a } } }
    assert_eq!(join(local::classes(&Default::default())), "l sa");
}

// Doc comments and other attributes on the module are accepted and dropped.
cva! {
    /// A documented config.
    #[allow(unused)]
    pub mod documented { base: ["d"] }
}

#[test]
fn attributes_on_the_module() {
    assert_eq!(join(documented::classes(&Default::default())), "d");
}

cva! { pub mod twice { base: ["first"], base: ["second"] } }

#[test]
fn a_repeated_field_takes_the_last() {
    assert_eq!(join(twice::classes(&Default::default())), "second");
}

#[test]
fn props_derive() {
    let a = cv::Props { size: Prop::Is(cv::Size::Sm), ..cvp() };
    let b = a.clone();
    assert_eq!(a, b);
    assert!(format!("{a:?}").contains("Sm"));
    assert_eq!(Prop::<bool>::default(), Prop::Unset);
}

// ---- #[tailwind] ---------------------------------------------------------------

mod tailwind {
    use gpui::{Div, InteractiveElement, Stateful, StyleRefinement, Styled, div};
    use gpui_utils::cva::{Applier, Prop, cva};
    use gpui_utils::tw;

    cva! {
        #[tailwind]
        pub mod tw_box {
            base: ["flex", "p-4"],
            variants: {
                tone: { red: ["bg-red-500", "hover:bg-zinc-100"], plain: [] },
                focus: { true: ["focus-visible:bg-red-500"], false: [] },
                wide: { true: ["md:p-4"] },
            },
            default_variants: { tone: red },
            compound_variants: [
                { conditions: { tone: red, focus: true }, class: ["hover:p-4"], class_name: ["hover-focus:text-sm"] },
            ],
        }
    }

    cva! { #[tailwind] pub mod tw_hover_one { base: ["hover:bg-zinc-100 hover:p-4"] } }
    cva! { #[tailwind] pub(crate) mod tw_crate { base: ["flex"] } }
    cva! { #[tailwind] mod tw_private { base: ["flex", "flex"] } }

    fn base_of<E: Styled>(mut e: E) -> StyleRefinement {
        e.style().clone()
    }

    #[test]
    fn classes_and_parts() {
        let props = tw_box::Props { focus: Prop::Is(true), ..Default::default() };
        assert_eq!(
            tw_box::classes(&props).join(" "),
            "flex p-4 bg-red-500 hover:bg-zinc-100 focus-visible:bg-red-500 hover:p-4 hover-focus:text-sm"
        );
        assert!(tw_box::parts("hover:bg-zinc-100").hover.is_some());
        assert!(tw_box::parts("focus-visible:bg-red-500").focus_visible.is_some());
        let both = tw_box::parts("hover-focus:text-sm");
        assert!(both.hover.is_some() && both.focus_visible.is_some());
        assert!(tw_box::parts("flex").hover.is_none());
    }

    #[test]
    fn apply_on_div_matches_tw() {
        let el: Div = tw_box::apply(div(), &Default::default());
        assert_eq!(base_of(el), base_of(tw!(div(), "flex p-4 bg-red-500")));
    }

    #[test]
    fn apply_on_stateful_div() {
        let props = tw_box::Props { focus: Prop::Is(true), wide: Prop::Is(true), ..Default::default() };
        let el: Stateful<Div> = tw_box::apply(div().id("x"), &props);
        assert_eq!(base_of(el), base_of(tw!(div().id("y"), "flex p-4 bg-red-500")));
    }

    #[test]
    fn hover_merges_across_class_strings() {
        // Two class strings with hover styles merge into the one hover call GPUI allows
        // (a second `.hover` would trip GPUI's debug assertion).
        let a = tw_box::parts("hover:bg-zinc-100").hover.unwrap();
        let b = tw_box::parts("hover:p-4").hover.unwrap();
        let merged = b(a(StyleRefinement::default()));
        let one = tw_hover_one::parts("hover:bg-zinc-100 hover:p-4").hover.unwrap()(StyleRefinement::default());
        assert_eq!(merged, one);
        let props = tw_box::Props { focus: Prop::Is(true), ..Default::default() };
        let _ = tw_box::apply(div(), &props);
    }

    #[test]
    fn same_named_function_is_an_applier() {
        let f = tw_box(Default::default());
        let el: Div = f.apply(div());
        assert_eq!(base_of(el), base_of(tw!(div(), "flex p-4 bg-red-500")));
        let _ = tw_crate::apply(div(), &Default::default());
        let _ = tw_private(Default::default())(div());
    }

    #[test]
    fn unknown_class_in_parts_is_a_no_op() {
        let f = tw_box::parts("not-in-the-config");
        assert_eq!((f.base)(StyleRefinement::default()), StyleRefinement::default());
    }

    /// Fixed: `#[tailwind]` configs take compiled classes in props, which style the element.
    #[test]
    fn class_prop_styles_the_element() {
        let props = tw_box::Props { tone: Prop::Null, class: vec![gpui_utils::tw_class!("bg-zinc-100")], ..Default::default() };
        assert_eq!(tw_box::classes(&props), vec!["flex", "p-4", "bg-zinc-100"]);
        assert_eq!(base_of(tw_box::apply(div(), &props)), base_of(tw!(div(), "flex p-4 bg-zinc-100")));
    }
}

// ---- compile-fail ---------------------------------------------------------------

#[test]
fn compile_fail() {
    crate::test_support::set_theme();
    trybuild::TestCases::new().compile_fail("src/cva.ui/fixtures/*.rs");
}
