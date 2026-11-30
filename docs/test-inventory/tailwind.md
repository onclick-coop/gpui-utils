# Tailwind tests: coverage of `tw!`

Source: `tailwindlabs/tailwindcss` v4.3.3 (the version `components` uses), all 79 test files listed below.

`tw!` does one part of Tailwind's job: it turns a class string into styles, at compile time, using the app's theme. Tailwind's compiler also parses CSS, resolves `@import` and `@theme`, writes CSS with selectors and source maps, runs plugins, and ships upgrade codemods and CLI, PostCSS, and Vite integrations. Those parts have no `tw!` counterpart. The theme-reading part is components-gpui's `scripts/tw/gen_tokens.py`, checked against the browser by components-gpui's theme test.

## How the class tests port

Tailwind's class tests call `run([...classes])` and expect either the CSS those classes produce or `''` when every class is invalid. A recorder reads each call and its expected result straight from the test file (the CSS sits in `toMatchInlineSnapshot`), giving a table of class, theme, and expected CSS declarations. Two generated tests then check `tw!`'s parser against every row:
- A class Tailwind rejects (`''`) must be rejected by `tw!`.
- A class Tailwind accepts must either map to GPUI styles equal to its CSS declarations, through a table from CSS properties to the GPUI style fields each one sets, or be listed in `docs/tailwind-unsupported.md` with the reason: no GPUI equivalent (`clip-path`, `mix-blend-mode`, most `grid-template-*` forms), a CSS feature GPUI lacks (selectors such as `*:`, `before:`, `group-hover:`), or not yet implemented.

The test fails on any class in neither state, so the unsupported list is complete by construction, and every entry there goes into the README's Differences.

### Recorder status

Until decision 2 in PLAN.md removed it, a Python recorder recorded 873 of the 877 `run` calls in `utilities.test.ts` and `variants.test.ts` (6,715 classes; 395 calls expect `''`). The other 4 build their class lists at runtime (`${prefix}-*` generated lists, and two permutation tests of sort order), and `compileCss` is used once, to check emitted CSS variables; all 5 were listed as skipped. Decision 4 replaces the recorder with Tailwind's own class list, checked by `crates/gpui-utils/src/tw.upstream.test.rs`.

### Each case's theme

`run` compiles `@tailwind utilities;` with no theme unless the test passes its own CSS. So `bg-red-500` is invalid in a test that defines no `--color-red-500`, and the same class is valid in one that does. The recorder keeps each call's CSS input, including inputs passed through a variable such as `input`. The checker turns that input's `@theme` block into a theme with components-gpui's `gen_tokens.py` parser, and runs `tw!`'s parser against that theme instead of the app's `tw.theme.json`. That needs the parser to take its theme as an argument, with the macro passing the app's.

Inputs that define their own utilities with `@utility` (the "custom utilities" tests, about 100 calls) test Tailwind's CSS-defined utilities. `tw!` has no `@utility` support; it hand-codes the few `components` defines (`drama-*`, `scrollable-feed`, the fluid sizes). Those calls are listed unsupported as a group (difference).

## Files

| File | Lines | Verdict | Coverage |
| --- | --- | --- | --- |
| tailwindcss/src/utilities.test.ts | 31509 | ported | every `run` and `compileCss` call (323 tests) through the recorder: each class accepted with matching styles, listed unsupported, or rejected |
| tailwindcss/src/variants.test.ts | 2891 | ported | each variant (`hover:`, `focus-visible:`, breakpoints `sm:` to `2xl:`, `max-*:`, `min-[...]:`, `group-*`, `peer-*`, `aria-*`, `data-*`, `has-*`, `not-*`, `*:`, `before:`, `motion-reduce:`, and the rest): supported ones map to GPUI's hover, focus-visible, and width checks; the rest are listed unsupported; invalid variants are rejected |
| tailwindcss/src/candidate.test.ts | 2141 | ported | `crates/tw-core/src/tw/mod.test.rs` (`candidate`): each case as the outcome it implies with real utilities, accepted like Tailwind, rejected like Tailwind, or rejected on purpose as listed in docs/tailwind-unsupported.md; the parse-tree details (decoded values, `raw`, compound nesting) have no counterpart |
| tailwindcss/src/css-functions.test.ts | 1573 | ported in part | `crates/tw-core/src/tw/mod.test.rs` (`css_function`): `theme(--x)` and `--theme(--x)` in arbitrary values resolve from the theme and reject unknown names; `--spacing(N)` needs `--spacing` and takes one value; `[--color:theme(...)]` is an arbitrary property, rejected on purpose. The functions in CSS declarations, at-rules, plugins, and config files are n/a |
| tailwindcss/src/index.test.ts | 7044 | ported in part | "Parsing theme values from CSS", 14 cases in the Python theme tests, removed with the Python scripts and to be ported as `scripts/tw/theme.test.ts` (decision 1) ( later values win, blocks merge, escaped names, `--key: initial`, `--ns-*: initial` sparing sub-namespaces, `--*: initial`, `default` precedence, and `inline`, `reference`, and `static` blocks read); important, arbitrary properties and variants, and variant stacking through `crates/tw-core/src/tw/mod.test.rs`. Its CSS output, sorting, `@apply`, keyframes, plugins, `@source`, and `@custom-variant` cases are n/a |
| tailwindcss/src/important.test.ts | 132 | ported in part | `!flex` and `flex!` parse and have no effect, since GPUI has no cascade (difference); the file's `@import ... important` cases are CSS output and n/a |
| tailwindcss/src/prefix.test.ts | 340 | n/a | the `prefix(tw)` option; `tw!` takes no prefix (rejected on purpose in `crates/tw-core/src/tw/mod.test.rs`); checked by searching it for class resolution against `@theme` input, which it doesn't use |
| tailwindcss/src/utils/decode-arbitrary-value.test.ts | 165 | port | `_` to space and `\_` to underscore in arbitrary values |
| tailwindcss/src/utils/segment.test.ts | 53 | port | splitting on `:` while skipping brackets and parentheses, which `split_prefix` does |
| tailwindcss/src/value-parser.test.ts | 219 | port | parsing values inside arbitrary values (functions, commas, spaces), for `tw!`'s arbitrary value support |
| tailwindcss/src/utils/replace-shadow-colors.test.ts | 141 | port | colored shadows (`shadow-red-500`), for GPUI's box shadows |
| tailwindcss/src/expand-declaration.test.ts | 629 | port in part | shorthand expansion (`margin`, `padding`, `inset`) as GPUI's per-side fields |
| tailwindcss/src/constant-fold-declaration.test.ts | 137 | port in part | folding `calc()` in values `tw!` computes at compile time |
| tailwindcss/src/canonicalize-calc-expressions.test.ts | 24 | port in part | as above |
| tailwindcss/src/compat/legacy-utilities.test.ts | 398 | ported | recorded with the utility tests: v3 names v4 still accepts (`bg-gradient-to-*`, `start-*`, `end-*`, `flex-grow`, `flex-shrink`, `max-w-screen-*`, `overflow-ellipsis`) map to their v4 forms |
| tailwindcss/src/compat/container-config.test.ts | 757 | n/a | the `container` utility configured through `@config` and JavaScript; components uses no config file; checked by searching it for class resolution against `@theme` input, which it doesn't use |
| tailwindcss/src/compat/screens-config.test.ts | 669 | n/a | breakpoints configured through `@config` and JavaScript; `tw!` reads breakpoints from `@theme`; checked by searching it for class resolution against `@theme` input, which it doesn't use |
| tailwindcss/src/compat/flatten-color-palette.test.ts | 32 | port in part | nested color names (`red-500`, `brand-primary-dark`) resolve from the generated theme |
| tailwindcss/src/compat/apply-config-to-theme.test.ts, apply-keyframes-to-theme.test.ts, config.test.ts, config/resolve-config.test.ts, plugin-api.test.ts | 7180 | n/a | JavaScript config files and the plugin API; components configures Tailwind in CSS |
| tailwindcss/src/plugin.test.ts | 69 | n/a | plugin authoring |
| tailwindcss/src/intellisense.test.ts | 784 | n/a | editor completions |
| tailwindcss/src/canonicalize-candidates.test.ts | 1549 | n/a | rewriting classes to canonical spellings for the upgrade tool |
| tailwindcss/src/sort.test.ts | 129 | n/a | class ordering for Prettier |
| tailwindcss/src/utils/compare.test.ts, escape.test.ts, brace-expansion.test.ts, to-key-path.test.ts | 286 | n/a | helpers for output and source scanning |
| tailwindcss/src/ast.test.ts, walk.test.ts, css-parser.test.ts, selector-parser.test.ts, attribute-selector-parser.test.ts | 4823 | n/a | the CSS compiler's own parser and tree |
| tailwindcss/src/at-import.test.ts | 653 | n/a | `@import` resolution |
| tailwindcss/src/source-maps/* (4 files) | 1669 | n/a | source maps |
| @tailwindcss-cli (4 files), @tailwindcss-node (3), @tailwindcss-postcss (3) | 1458 | n/a | build integrations |
| @tailwindcss-upgrade (22 files) | 4142 | n/a | the v3 to v4 migration tool |

Every file is read in full while writing its port; the `n/a` rows are read to confirm they don't decide what a class means.
