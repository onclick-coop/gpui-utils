## after 0.1.0

- [ ] `cargo publish` tw-core, then gpui-utils-macros, then gpui-utils, once a crates.io release is wanted

## release 0.2.0

- [ ] `routes!` parser and checks in tw-core: duplicates, unknown redirect targets, redirect loops, targets needing params (PLAN.md, Release 0.2.0)
- [ ] `routes!` expansion: the named enum, params as variant fields, `title`, `parent`, `name`, and the `Routes` trait
- [ ] Router generic over `Routes`: `init`, `push` and `replace` take the enum and return `()`; `CurrentRoute<R>` replaces `Route`; `RouteRecord`, `RouteLocation` and `NoMatch` removed
- [ ] Port `router.test.rs` to `routes!`, keeping every behavior it checks, and add trybuild cases in `src/router.ui/` for each rejected config
- [ ] README routing section rewritten around `routes!`
- [ ] `aspect-*` through GPUI's `aspect_ratio`, with tests, and its group removed from `docs/tailwind-unsupported.md`
- [ ] `focus:` through GPUI's `.focus(…)`, with tests, and its group removed from the unsupported list
- [ ] `group-hover:` through GPUI's named groups and a `group` class on the parent, with tests, and its group removed from the unsupported list
- [ ] Check what GPUI draws for each `scrollbar_width`, then map `scrollbar-auto`, `scrollbar-thin` and `scrollbar-none`, with tests, and remove the group from the unsupported list
- [ ] Version 0.2.0 in all three crates; fmt, clippy, doc and tests clean
- [ ] Commit and push; the release workflow cuts the release and tags `0.2.0`

## tests

- [ ] Decide whether `tw-core`'s parser upstream checks live beside the parser, with their own upstream loader, or in `gpui-utils` with the rest

## scripts

- [ ] `scripts/upstream/sources.json` and `fetch.ts`: shallow, sparse clones at pinned tags (decision 12)
- [ ] `vp run check`: fetch, run every script, then `cargo test` (decision 13)
- [ ] Record each data file's upstream version, and fail a test when it differs from the pin (decision 13)
- [ ] Pin the rest of the upstream packages in `scripts/package.json` (decision 11)

## tw

- [ ] `scripts/tw/theme.ts` and `theme.test.ts`, porting the removed Python theme code and its 14 tests (decisions 1, 4)
- [ ] `scripts/tw/classes.ts`: the class list plus one sample per variant and arbitrary-value family; fill in `tailwind_classes_match` (decision 4)
- [ ] Fill in `tailwind_styles_match` with the theme loaded `theme(inline)`, a plain `calc()` evaluator, and `--tw-*` fallbacks; list the composition-variable classes as exceptions (decisions 4, 15)
- [ ] Point `docs/test-inventory/tailwind.md` at `scripts/tw/theme.ts` instead of components-gpui's `gen_tokens.py`

## cva

- [ ] `scripts/cva/cases.ts`: class-variance-authority 0.7.1's test file run live, keeping the two groups the old recorded copy added (decision 5)
- [ ] A runtime resolver in tw-core that shares `cva!`'s resolution, checked against `cva!` by a few tests; fill in `cva_cases_match` (decision 5)

## tsx

- [ ] `scripts/tsx/trees.ts`, a test-only tree serializer for the parser, and hand-written Rust versions of cases Rust can't lex; fill in `tsx_cases_match` (decision 6)

## query

- [ ] `scripts/query/names.ts`, and the README's differences as an exceptions list; fill in `tanstack_names_are_covered` (decision 7)
- [ ] `docs/test-inventory/query.md`: scope and exceptions (decision 7)

## router

- [ ] At least one test per public function (decision 8)
- [ ] `docs/test-inventory/router.md`: scope and exceptions (decision 8)

## reactive

- [ ] `docs/test-inventory/reactive.md`: scope and exceptions (decision 9)
