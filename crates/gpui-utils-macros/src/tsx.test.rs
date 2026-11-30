use super::{decode_entities, jsx_text};

/// swc's `jsx_text` test (crates/swc_ecma_transforms_react/src/jsx/tests.rs).
#[test]
fn jsx_text_rules() {
    let cases = [
        (" ", " "),
        ("Hello world", "Hello world"),
        ("  Hello world  ", "  Hello world  "),
        ("", ""),
        ("   ", "   "),
        ("\t\t", "\t\t"),
        ("Hello\nworld", "Hello world"),
        ("  Hello  \n  world  ", "  Hello world  "),
        ("Hello\n\nworld", "Hello world"),
        ("Hello\n  \n  world", "Hello world"),
        ("  Hello  \n  world  \n  test  ", "  Hello world test  "),
        (" \n ", ""),
        ("\n\n\n", ""),
        ("  \n  \n  ", ""),
        ("Hello\rworld", "Hello world"),
        ("Hello\r\nworld", "Hello world"),
        ("\t Hello \t\n\t world \t", "\t Hello world \t"),
    ];
    for (input, expected) in cases {
        assert_eq!(jsx_text(input), expected, "{input:?}");
    }
}

/// swc's parser entity fixtures (`jsx/entities` and `jsx/basic` in swc_ecma_parser's test suite).
#[test]
fn entities() {
    let cases = [
        ("&amp;", "&"),
        ("&ampr;", "&ampr;"),
        ("&#x0026;&#38;", "&&"),
        ("&nbsp;", "\u{a0}"),
        ("&#1114112;", "&#1114112;"),
        ("&#x110000;", "&#x110000;"),
        ("&#;", "&#;"),
        ("&#x;", "&#x;"),
        ("&#xG;|&#X41;|&#+65;|&#x+41;|&#-1;|&#x-1;", "&#xG;|&#X41;|&#+65;|&#x+41;|&#-1;|&#x-1;"),
        ("&#65 &amp; &#x41 &lt;", "&#65 & &#x41 <"),
        ("&é;&amp;&中文;", "&é;&&中文;"),
        ("&#0;&#x10FFFF;&#1114111;", "\u{0}\u{10FFFF}\u{10FFFF}"),
        ("&#00000065;&#x0041;", "AA"),
        ("& &amp; &amp;& &gt;", "& & && >"),
        ("&#55357;&#56832;", "😀"),
        ("&#xD83D;&#xDE00;", "😀"),
        ("&#xD83D;&#56832;", "😀"),
        ("&#xD800;", "\u{FFFD}"),
        ("&#xDC00;", "\u{FFFD}"),
        ("&#xDC00;&#xD800;", "\u{FFFD}\u{FFFD}"),
        ("&#xD800;&#xD83D;&#xDE00;", "\u{FFFD}😀"),
        ("&#xD83D;&amp;&#xDE00;", "\u{FFFD}&\u{FFFD}"),
        ("&#xD83D;é&#xDE00;", "\u{FFFD}é\u{FFFD}"),
        ("&#x1g4q9;", "&#x1g4q9;"),
        ("&#1f4a9;", "&#1f4a9;"),
    ];
    for (input, expected) in cases {
        assert_eq!(decode_entities(input), expected, "{input:?}");
    }
}
