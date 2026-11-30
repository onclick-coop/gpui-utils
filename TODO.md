## release 0.1.0

- [x] `THIRD_PARTY_NOTICES.md`, with each license and copyright line checked at its pinned version (Release: third-party notices)
- [x] README: what it is, one example per macro, decision 15's stance, and a link to PLAN.md (Release)
- [x] Cargo metadata: `description` for gpui-utils, and `repository`, `readme`, `keywords` and `categories` for all three crates (Release)
- [x] A version on each path dependency (`tw-core`, `gpui-utils-macros`) (Release)
- [x] Decide whether `gpui-pre` moves from `=0.3.12` to 0.3.15
- [x] Mark the five upstream tests `#[ignore = "needs vp run check"]` (Release: what 0.1.0 is)
- [x] `cargo fmt --check`, `cargo clippy --workspace --all-targets` and `cargo doc --no-deps` clean (Release)
- [x] Initial commit with `git add -A`, create the public GitHub repo, and push (Release)
- [x] Tag `v0.1.0` (Release)

## after 0.1.0

- [ ] `cargo publish` tw-core, then gpui-utils-macros, then gpui-utils, once a crates.io release is wanted

## release 0.2.0

- [ ] `routes!` parser and checks in tw-core: duplicates, unknown redirect targets, redirect loops, targets needing params (PLAN.md, Release 0.2.0)
- [ ] `routes!` expansion: the named enum, params as variant fields, `title`, `parent`, `name`, and the `Routes` trait
- [ ] Router generic over `Routes`: `init`, `push` and `replace` take the enum and return `()`; `CurrentRoute<R>` replaces `Route`; `RouteRecord`, `RouteLocation` and `NoMatch` removed
- [ ] Port `router.test.rs` to `routes!`, keeping every behavior it checks, and add trybuild cases in `src/router.ui/` for each rejected config
- [ ] README routing section rewritten around `routes!`
- [ ] Version 0.2.0 in all three crates; fmt, clippy, doc and tests clean
- [ ] Commit and push; the release workflow cuts the release

## tests

- [x] Move every test beside its code as `foo.test.rs`, with upstream checks as `*.upstream.test.rs` and trybuild cases in `src/<domain>.ui/` (decision 14)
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
