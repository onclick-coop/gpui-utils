# swc JSX tests: port plan for `tsx!`

Source: swc 1.16.22, read in full: `crates/swc_ecma_transforms_react` (its inline tests in `src/jsx/tests.rs` and its 94 fixture directories) and the JSX fixtures in swc_ecma_parser's test suite, under `jsx/` (`basic`, `errors`, `entities`). The parser's `tsc` JSX corpus copies TypeScript's suite, covered in `typescript-jsx.md`; the Flow corpus is listed at the end.

Status: ported in `crates/gpui-utils/src/tsx.swc.test.rs` (14 tests) and `src/tsx.ui/swc/` (13 compile-fail cases), with the text and entity rules also in the macros crate's `jsx_text_rules` and `entities` unit tests and the tsx fixtures. Differences: a bare `>` in text and a closure-like `() => {}` in text are accepted as text, read from the source, where swc rejects them; `< key="nope"></>` reads as a tag named `key`, since tokens carry no spacing between `<` and a name; the namespaced `a:b` attribute and hyphenated tags have no counterpart.

Rust 1.88 stabilized `Span::line()`, `Span::column()`, and `Span::source_text()` for proc macros, so `tsx!` can recover each text run's original spacing and characters. That lets it apply JSX's text rules exactly instead of Rust's token spacing, and decode entities written in bare text. The plan below assumes it does.

## Transform inline tests (src/jsx/tests.rs)

| Test | Checks | Verdict | Port |
| --- | --- | --- | --- |
| jsx_text | JSX text rules: a single line keeps its whitespace; multi-line text trims each line and joins lines with one space; whitespace-only multi-line text is empty; `\r`, `\r\n`, and tabs behave like newlines and spaces | runtime | each case as text inside `tsx!{<div>...</div>}`, checking the rendered text; a unit test of the text function with the same table |
| jsx_attr_str_preserves_line_terminators | newlines inside attribute strings are kept | runtime | `title="a\nb"` keeps the newline |
| jsx_text_with_raw_entity_whitespace_matrix | whitespace produced by an entity (`&#32;`) survives line trimming, plain whitespace doesn't | runtime | the 11 cases, as bare text in `tsx!` |
| build_entity_mask_valid_invalid_and_numeric_entities | which characters came from entities, including surrogate pairs written as two entities | runtime | covered by the entity fixtures below, through the rendered text |
| jsx_text_with_entity_mask_preserves_wtf8_surrogates | lone surrogates survive | n/a | Rust strings are UTF-8 and can't hold lone surrogates; a lone surrogate entity becomes U+FFFD (difference) |

## Transform fixtures (94 directories)

These check the JavaScript swc writes: the classic and automatic runtimes, `pure` annotations, pragma comments, auto-imports, spread helpers (`_extends`, `Object.assign`), `__self` and `__source` debug props, React Refresh registration, and source locations. A leading `.` disables a fixture in swc's own run.

All are n/a as emit tests. Two behaviors in them are reader-visible and are ported:
- Spread order (wraps-props-in-react-spread-for-first, middle, and last spread attributes; avoids-spread): attributes and a spread combine with later values winning. Covered by the spread rows in `typescript-jsx.md`.
- Comments next to children (should-properly-handle-comments-adjacent-to-children): comments produce no children. A runtime test checks the child count.

Directories: `jsx/react` (15), `jsx/react-automatic` (9), `jsx/autoImport` (6), `jsx/removed-options` (4), `jsx/pure` (4), `jsx/runtime` (3), `jsx/regression` (2), `jsx/spread-transform` (2), `jsx` top level (8), `jsx-transform` (3), `jsx-self` and `jsx-source`, `refresh` (26), `source-locations` (6), `script` (8).

## Parser: jsx/basic

| Fixture | Input | Verdict | Port |
| --- | --- | --- | --- |
| 1, 5 | `<a />` | compile-pass | covered |
| 2 | `<n:a n:v />` | n/a | namespaced names |
| 3 | `<a n:foo="bar"> {value} <b><c /></b></a>` | n/a | namespaced attribute; the rest is covered |
| 4 | `b={" "} c=" " d="&amp;" e="&ampr;"` | runtime | attribute strings decode `&amp;` to `&` and leave the unknown `&ampr;` as written |
| 6 | `<日本語></日本語>` | compile-fail | an unknown element |
| 7 | `<AbC-def test="&#x0026;&#38;"> bar baz </AbC-def>` | runtime | entities in an attribute decode to `&&`; the hyphenated tag is n/a |
| 8 | `b={x ? <c /> : <d />}` | compile-pass | `b={if x { tsx!{<c/>} } else { tsx!{<d/>} }}` |
| 10 | `<a>{/* comment */}</a>` | runtime | no children |
| 11 | `<div>@test content</div>` | runtime | renders "@test content" from the source text |
| 12 | `<div><br />7x invalid-js-identifier</div>` | n/a | `7x` is not a Rust token, so rustc rejects it before `tsx!` sees it (difference: such text needs quotes) |
| 14, 15 | `<a.b></a.b>`, `<a.b.c></a.b.c>` | compile-pass | `<a::B></a::B>` paths |
| 16 | `(<div />) < x` | compile-pass | covered by tsxCorrectlyParseLessThanComparison1 |
| 17, 18, 19 | spreads alone, before, and after attributes | compile-pass and compile-fail | alone and before attributes pass; attributes before a spread fail (see `typescript-jsx.md`) |
| 20 | `<A aa={aa.bb.cc} bb={bb.cc.dd}><div>{aa.b}</div></A>` | compile-pass | covered |
| 21 | `<div {...c}> {...children}{a}{...b}</div>` | compile-pass | spread children: `{..iter}` children |
| 22 | ` ` in text is not an escape | runtime | renders the six characters ` ` |
| asi | `let x` then `<div />` on the next line | n/a | JavaScript semicolon insertion |
| custom/issue-517, 542 | text with inline elements: `Click <em>New melody</em> listen to…` | runtime | text and element children render in order with their spaces |
| custom/issue-614 | spaces around `=` in attributes | compile-pass | `test = "5"` parses |
| custom/issue-615, 720, 812, tpl, tpl-space | not JSX-specific | n/a | JavaScript parsing |
| custom/unary, unary-paren | a ternary of elements in children, with and without parentheses | compile-pass | `{if loading { tsx!{...} } else { tsx!{...} }}` |
| empty-expression-container | `<a>{}</a>` | runtime | no children |
| entity | surrogate pairs as entities, and invalid `&#foo;`, `&#xbar;` | runtime | pairs decode to one character; invalid entities stay as written |
| fragment-1 to 6 | empty fragments, text in fragments, nested fragments, comments in the fragment's opening, mixed children | compile-pass and runtime | each renders its children in order; nested fragments flatten |
| issue-10635 | `=` as text after an attribute | runtime | renders "=" |
| issue-10692 (input and case1 to 5) | `=` text next to elements and fragments | runtime | renders "=" in the right place |
| issue-10698 | member tags whose segments are keywords (`widget.component.type`), namespaced, hyphenated | compile-pass | `<widget::component::r#type/>`; namespaced and hyphenated are n/a |
| issue-10729 | keyword attribute names (`if`, `for`, `while`, `null`) | compile-pass | keyword props as raw identifiers (`r#if`) or with a `tsx!` keyword rename |
| issue-10889 | `<module.a-b.c-d />`, `<await />` | n/a | hyphenated member segments; `await` is a Rust keyword usable only as `r#await` |
| issue-11134 | object-valued prop next to a hyphenated attribute | compile-pass | object prop as a struct literal; the hyphenated attribute is n/a |
| issue-2075 | an object literal with a keyword key as a prop value | n/a | JavaScript object keys |
| issue-2264 | `//` and `/* */` comments as children | runtime | no children (they are Rust comments) |
| issue-6522 | ASI before a tag | n/a | JavaScript semicolon insertion |
| keyword-tag | `<var></var>` | compile-fail | unknown element |
| namespace-tag | `<Foo:Bar />` | n/a | namespaced names |
| nonentity, nonentity-decimal | `&#x1g4q9;`, `&#1f4a9;` | runtime | left as written |
| raw-arrow-text | `hello -> there` | runtime | renders "hello -> there" |
| string, template | lone surrogate escapes in JS strings | n/a | Rust strings can't hold lone surrogates |
| yield-tag | `yield <a></a>` | n/a | generators |

## Parser: jsx/errors

| Fixture | Input | Verdict | Port |
| --- | --- | --- | --- |
| adjacent-tags | `<div>one</div><div>two</div>` | compile-fail | "wrap several elements in <>...</>" |
| attribute-arbitrary-expression | `bar=bar()` | compile-fail | "attribute values are string literals or {expr}" |
| attribute-empty-expression | `bar={}` | compile-fail | "expected an expression" |
| attributes-in-fragment | `< key="nope"></>` | compile-fail | "fragments take no attributes" |
| html-comment | `<!--a` | compile-fail | rejected |
| issue-10586, issue-6977/1, issue-6977/2 | `c={...b}` | compile-fail | "a spread is an attribute of its own" |
| issue-10601 | `>` in text | runtime | with source text, `tsx!` can accept `>` in text; swc rejects it, so this is a difference only if accepted |
| issue-11650, unicode-escape-in-identifier | unicode escapes in tag names | n/a | no escapes in Rust identifiers |
| issue-3523, issue-387-1 to 5 | destructuring and object syntax | n/a | JavaScript |
| nested-fragment-unclosed | `<><></>` | compile-fail | "unclosed <>" |
| unclosed-tag | `<foo>yes` | compile-fail | "unclosed <foo>" |
| unexpected_token_did_you_mean_or_gt | `<T>() => {}</T>` | compile-fail | a closure as text fails |
| unterminated-string | `<foo bar="` | compile-fail | rejected by rustc |
| wrong-closing-tag-fragment, wrong-closing-tag, wrong-opening-tag-fragment | mismatched tags | compile-fail | "expected </Foo>" |

## Parser: jsx/entities (25 directories)

Each is a runtime test: the same entities in an attribute string and in bare text, checking the rendered string.

| Fixture | Rule |
| --- | --- |
| attribute-quotes, decimal-out-of-range-attribute, decimal-out-of-range-text, hex-out-of-range-attribute, hex-out-of-range-text | a code point above U+10FFFF stays as written |
| empty-decimal-attribute, empty-decimal-text, empty-hex-attribute, empty-hex-text | `&#;` and `&#x;` stay as written |
| invalid-numeric | `&#xG;`, `&#X41;`, signs, and overflow stay as written |
| jsx-delimiters | an entity cut off by a tag or `{` stays as written |
| missing-semicolon | entities without `;` stay as written |
| non-ascii-entity | `&é;` and `&中文;` stay as written; `&amp;` decodes |
| numeric-boundaries | `&#0;`, `&#x10FFFF;`, `&#1114111;` decode |
| numeric-leading-zeros | leading zeros are allowed |
| stray-ampersand | a lone `&` stays |
| surrogate-pair-decimal, surrogate-pair-hex, surrogate-pair-mixed | a high and low surrogate entity pair decodes to one character |
| surrogate-high, surrogate-low, surrogate-reversed, surrogate-repeated-high, surrogate-before-empty, surrogate-before-invalid, surrogate-named-between, surrogate-text-between | an unpaired surrogate becomes U+FFFD in Rust (difference: JavaScript keeps the lone surrogate) |

## Parser: other corpora

- `tsc` (47 files): copies of TypeScript's JSX conformance cases, covered in `typescript-jsx.md`.
- `flow-hermes/corpus/JSX` (21) and `JSX_invalid` (3), each read:

| Fixture | Input | Verdict | Port |
| --- | --- | --- | --- |
| gt_in_attribute, rcurly_in_attribute | `bar=">"`, `bar="}"` | runtime | the attribute string keeps the character |
| html_entity_at_start_of_child | `<div>&nbsp;</div>` | runtime | renders U+00A0 |
| invalid_unpaired_gt | `<foo>></foo>` | runtime or compile-fail | as swc's issue-10601: accepted only if `tsx!` reads `>` from source text |
| invalid_unpaired_rcurly | `<foo>}</foo>` | n/a | not a valid Rust token stream |
| jsx_type_args, jsx_type_args_multiple, jsx_type_args_with_children, jsx_type_args_types_disabled | `<Component<string> />` | compile-pass | `<Component::<String>/>` (Rust needs the turbofish) |
| jsx_type_args_implicit | `<Component<_> />` | compile-pass | `<Component::<_>/>` |
| migrated_0000, 0001, 0002 | `{}`, `{ }`, `{  }` children | runtime | no children |
| mismatched_closing_tag, mismatched_closing_tag_child, mismatched_closing_tag_member | mismatched closers | compile-fail | "expected </bar>" |
| missing_closing_tag_child, missing_closing_tag_parent | unclosed children or parents | compile-fail | "unclosed <bar>" |
| partial_closing_tag, partial_opening_tag, partial_opening_tag_frag | `</b`, `<b`, `<` inside children | compile-fail | rejected |
| JSX_invalid migrated_0000 | `(<div />) < x` | compile-pass | covered by tsxCorrectlyParseLessThanComparison1 |
| JSX_invalid migrated_0001, 0002 | adjacent roots, with and without a comment between | compile-fail | "wrap several elements in <>...</>" |

## What this asks of `tsx!`

- Read each bare text run's source text through `Span::source_text()` and line and column, then apply JSX's text rules: keep a single line's whitespace, trim and join lines, drop whitespace-only lines, and keep entity-made whitespace.
- Decode HTML entities in bare text and in attribute strings with JSX's rules: named, decimal, and hex; leave malformed or out-of-range ones as written; join surrogate pairs; replace lone surrogates with U+FFFD.
- Clear parse errors for adjacent roots, empty or unbraced attribute expressions, attributes on fragments, spread inside an attribute value, unclosed and mismatched tags.
