# gpui-utils plan

Organized by domain. tw, cva and tsx have a macro; a proc-macro crate can only export macros, so each has its runtime side in `gpui-utils`, its compile-time entry point in `gpui-utils-macros`, and, for tw and cva, its parsers in the plain library `tw-core`, which tests and scripts can call. Every domain's tests are one test target of the same name. A domain stays one flat file until it has seams worth splitting on. The decision log at the end says why, and what's still to build.

gpui-utils/
  Cargo.toml                      the workspace: the three crates below
  Cargo.lock
  LICENSE                         MIT, copyright Onclick LLC
  README.md                       what it is, one example per macro, and links to this file and TODO.md
  THIRD_PARTY_NOTICES.md          the notices and licenses of the projects our code and tests are translated from
  PLAN.md                         this file
  TODO.md                         what's left to build, by domain
  .gitignore                      target/ and node_modules/
  rustfmt.toml                     the house width: 140 columns, small heuristics at Max
  .github/
    workflows/
      check.yaml                  two jobs, fmt + clippy + docs and tests, each with a timeout; runs on pull requests and gates a release
      release.yaml                on a push to main that changes more than docs: the checks, then a GitHub release tagged release-<run number>
  crates/
    tw-core/                      the tw parser and the cva config parser, as a plain library (decision 10)
      Cargo.toml
      LICENSE, README.md, THIRD_PARTY_NOTICES.md
                                  links to the root's, so the published crate carries them
      src/
        lib.rs                    the public surface: `tw` and `cva`; not a barrel
        tw/
          mod.rs                  parse, Styles, Bound, parse_class, split_prefix, the ch font: every class, with at most one state or breakpoint prefix
          value.rs                what every other file reads values with
            - number, spacing, Length, arbitrary_length, ch_length
            - css_px, css_number, color_value, hex_color, alpha_value, split_modifier, rgba
            - var_value, arbitrary_var, fluid_px
          gradient.rs             gradient_stop, finish_gradient: bg-linear-*, from-*, to-* into one gradient
          shadow.rs               shadow_class, parse_shadows, css_color, finish_shadows: shadow, inset-shadow, ring, ring-offset and inset-ring layers per state
          layout.rs               layout_utility: display, position, sizing, spacing, flex and grid
          utility.rs              utility, rounded, var_utility, is_transition: typography, color, borders, effects and the rest
          parts.rs                parts_tokens: a class string as TwParts, for cva!'s tailwind mode and tw_class!
          tokens.rs               Theme, load, theme, path, with_theme: the calling crate's tw.theme.json
          mod.test.rs             the parser's own cases, from Tailwind 4.3.3's candidate.test.ts and css-functions.test.ts
        cva.rs                    a cva config parsed and checked
          - CvaInput, Variant, Condition, Compound, Key: the parsed config
          - check: every `#[tailwind]` class parses, true/false variants take only true or false, each default is a value
          - variant_ident, type_ident, is_bool, all_classes
        routes.rs                 a routes! config parsed and checked
          - RoutesInput, Route: the routes, parents before their children
          - check: no name twice, every redirect to a route that exists and takes no params, no redirect loop, no params on a route with children
        routes.test.rs

    gpui-utils-macros/            the proc-macro crate: entry points that call tw-core
      Cargo.toml
      LICENSE, README.md, THIRD_PARTY_NOTICES.md
                                  links to the root's
      src/
        lib.rs                    tw!, tw_class!, tw_color!, cva!, routes!, tsx!, #[derive(Props)]
        tw_expand.rs              a `tw!` call's base, hover, focus-visible and breakpoint calls
        cva_expand.rs             a checked cva config's module: an enum or bool per variant, Props, classes, and for `#[tailwind]` configs parts and apply
        routes_expand.rs          a checked routes! config's enum: a variant per route with params as fields, name, title, parent and redirect, and the Routes impl
        routes_expand.test.rs
        tsx.rs                    TSX-like markup into GPUI builder calls
          - Node, Tag, Attr, parse_node: the markup tree
        tsx.test.rs               swc's JSX text and entity rules, against the parser directly
        props.rs                  #[derive(Props)]: a typed builder whose required props are checked at compile time

    gpui-utils/                   the runtime crate apps depend on
      Cargo.toml                  the `query` feature, on by default, pulls in swr-core and swr-gpui-pre; tw-core as a dev-dependency
      LICENSE, README.md, THIRD_PARTY_NOTICES.md
                                  links to the root's
      tw.theme.json               the design tokens `tw!` resolves for this crate's own tests
      wip/                        where trybuild writes a case's output until it has a .stderr; ignored by its own .gitignore
      src/
        lib.rs                    one `mod` per domain, and re-exports gpui and the macros; not a barrel; `extern crate self as gpui_utils` lets the macros' paths resolve in the crate's own tests
        test_support.rs           test-only: set_theme, which points trybuild's cases at tw.theme.json once per binary, and upstream, which reads target/upstream/<domain>.json and fails naming `vp run check`
        tw.rs                     the runtime side of `tw!`
          - viewport_width, set_viewport_width: the window width breakpoint classes compare against
          - TwExt, TwFields: styles and style fields GPUI's `Styled` has no method for
          - fluid_px, fluid_at: a size that scales between two viewport widths
          - TwClass, TwParts, apply_parts: a class string's base, hover, focus-visible and breakpoint parts, applied at runtime
          - TwColor: a theme color's channels, as `tw_color!` resolves it
        tw.test.rs                `tw!` and `cva!` with the new classes compiled and rendered: aspect ratios measured, and the layout space each scrollbar width reserves, since GPUI paints no scrollbar
        tw.upstream.test.rs       decision 4: the class diff and the styles comparison, with GPUI's Style written back as CSS; waits on upstream data
        cva.rs                    the runtime side of `cva!`
          - Prop: Unset (`undefined`, the default applies), Null (`null`, the variant is off), Is(value)
          - ClassValue, cx: clsx's class joining
          - Applier: applies a config's classes to an element
        cva.test.rs               every `cva!` feature and edge case, and the trybuild runner
        cva.upstream.test.rs      decision 5: each upstream case resolved by ours; waits on upstream data
        cva.ui/
          fixtures/               what must not compile, with the expected errors
        tsx.rs                    re-exports `tsx!`, and holds its tests
        tsx.test.rs               `tsx!` basics
        tsx.fixtures.test.rs      renders, text checks and trybuild cases for `tsx!` and `#[derive(Props)]`
        tsx.swc.test.rs           swc 1.16.22's and Deno 2.9.8's JSX cases, ported
        tsx.typescript.test.rs    TypeScript 5.6.3's JSX conformance cases, ported
        tsx.vue.test.rs           Vue's babel-plugin-jsx 3.0.0 tests, ported
        tsx.vue_core.test.rs      vue core's JSX cases, ported
        tsx.upstream.test.rs      decision 6: upstream cases matched to ours; waits on upstream data
        tsx.ui/
          basics/, fixtures/, swc/, typescript/, vue_core/
                                  trybuild cases per suite; fixtures/ holds pass_* cases too
        props.rs                  props for `#[derive(Props)]`, which works with or without `tsx!`
          - Unset, Set: whether a required prop has been given
          - FromChildren: children into a Vec, or exactly N into an array
        query/                    TanStack Query v5 in snake case, on swr-core; behind the `query` feature
          README.md               an example and the differences from TanStack, which decision 7's exceptions come from
          mod.rs                  the public surface
          mod.upstream.test.rs    decision 7: TanStack's test and API names mapped to ours; waits on upstream data
          test_util.rs            test-only: a client on the test executor, fake-timer steps, reading a future's result later
          types.rs                QueryStatus, FetchStatus, QueryState, QueryError, Retry, RetryDelay, RefetchOn, NetworkMode, DefaultOptions, AbortSignal
          key.rs                  Key, QueryKey, query_key!, query_prefix!
          options.rs              QueryOptions
          query.rs                Query, CachedQuery
          query.test.rs           TanStack's query.test.tsx, ported
          cache.rs                QueryCache, QueryFilters, InvalidateQueryFilters, RefetchType
          client.rs               QueryClient, RefetchOptions
          client.test.rs          TanStack's queryClient.test.tsx, ported
          observer.rs             QueryObserver, QueryObserverResult, QuerySubscription
          observer.test.rs        TanStack's queryObserver.test.tsx, ported
          mutation.rs             Mutation, MutationCache, MutationObserver, MutationOptions, MutationState, MutationStatus
          mutation.test.rs        TanStack's mutations.test.tsx, ported
          retryer.rs              retries and their delays
          gpui.rs                 provide_query_client, use_query_client, use_query, use_mutation, focus_manager
          gpui.test.rs            the GPUI bindings
        router.rs                 inspired by Vue Router: routes by name from routes!, with no paths, query or hash
          - routes!, Routes, CurrentRoute, Router
          - init, router, current, push, replace, go, back, forward, bind_keys
        router.test.rs            decision 8
        router.ui/
          routes/                 each route config routes! rejects, and each navigation the types reject
        reactive.rs               Vue's `ref()` and `reactive()` names over GPUI's keyed element state
          - Ref, use_ref, use_keyed_ref, reactive
        reactive.test.rs          decision 9

  scripts/                        Node and TypeScript (decision 1); the scripts in decisions 4-7 and 12-13 come next
    ci/
      create-release.sh           tags release-<run number>, with the commits since the last release-* tag as notes, as the *-utils repos do; tags the version too (bare, as `0.1.0`) when it's new
    package.json                  upstream packages, pinned exactly (decision 11): tailwindcss 4.3.3 so far
    package-lock.json

  docs/
    tailwind-unsupported.md       every Tailwind class `tw!` rejects, grouped with a reason
    test-inventory/               each upstream suite, what's ported, and the exceptions
      cva.md                      class-variance-authority 0.7.1 and the 1.0 beta
      tailwind.md                 Tailwind 4.3.3's test files
      swc-jsx.md                  swc 1.16.22's JSX cases
      deno-jsx.md                 Deno 2.9.8's JSX cases
      typescript-jsx.md           TypeScript 5.6.3's JSX conformance cases
      vue-jsx.md                  Vue's babel-plugin-jsx 3.0.0
      vue-core.md                 vue core's JSX cases

## Commands

- `cargo test` runs everything but the upstream tests. The first run compiles gpui and takes a while.
- `cargo test -- --ignored` runs the upstream tests (`*.upstream.test.rs`), which fail, naming `vp run check`, until the scripts write their data.
- `cargo test -p gpui-utils <domain>::` runs one domain's tests: `tw::`, `cva::`, `tsx::`, `query::`, `router::`, `reactive::`.
- `cargo test -p tw-core` runs the parser's own cases.
- `cargo test --no-default-features` skips query.
- `TRYBUILD=overwrite cargo test -p gpui-utils <domain>::` rewrites that domain's expected compile errors.
- `TSX_FIXTURE=<name> cargo test -p gpui-utils fixtures_ui` runs one tsx fixture.

## Release 0.1.0

**Open source, MIT.** gpui-utils is open source under the MIT license, like Onclick's other open packages (`mermaid-parser`, `fast-balanced-match`), copyright Onclick LLC. It lives in a public GitHub repo; 0.1.0 ships there, tagged, and isn't published to crates.io. Every crate takes `license.workspace = true` from the root's `license = "MIT"`.

**Third-party notices.** Code and tests translated from other projects keep their notices in one `THIRD_PARTY_NOTICES.md` at the root: each project's copyright line, license, version, what was taken, and where it lives, followed by the full MIT and Apache-2.0 texts and any upstream `NOTICE` file. The projects are Tailwind CSS 4.3.3 (MIT), class-variance-authority 0.7.1 (Apache-2.0), clsx (MIT), swc 1.16.22 (Apache-2.0), TypeScript 5.6.3 (Apache-2.0), Deno 2.9.8 (MIT), Vue's babel-plugin-jsx 3.0.0 and vue core (MIT), and TanStack Query v5 (MIT). Each license and copyright line is checked against the pinned version before release. An API shape or behavior we match with our own code needs no notice (Vue Router's API, for example), and nothing fetched into `target/` is redistributed.

**What 0.1.0 is.** 0.1.0 ships what's in the tree today: `tw!`, `tw_class!`, `tw_color!`, `cva!`, `tsx!`, `#[derive(Props)]`, query, router and reactive in `gpui-utils`, with the `tw-core` parser and `gpui-utils-macros`. Every hand-written and ported test passes. The upstream comparisons (decisions 4–7) aren't in 0.1.0: their five tests are marked `#[ignore = "needs vp run check"]`, so `cargo test` is green, and they come back as the scripts land. Everything else in TODO.md is after 0.1.

**gpui-pre.** 0.1.0 stays on `gpui-pre = "=0.3.12"`, though 0.3.15 is out: components-gpui and its `gpui-pre-platform` pin the same exact version, and an exact pin means every crate in an app must agree, so moving it is a change made in step with them.

**Steps.** The repo starts with one initial commit of the whole tree. A release needs `cargo fmt --check`, `cargo clippy --workspace --all-targets` and `cargo doc --no-deps` clean, a README (what it is, one example per macro, decision 15's stance, a link to this file), and full Cargo metadata (`description`, `repository`, `readme`, `keywords`, `categories`). Path dependencies also carry a version, so the crates can publish to crates.io later, in dependency order: `tw-core`, then `gpui-utils-macros`, then `gpui-utils`. Releases and versions are two systems (decision 18).

## Release 0.2.0

**What 0.2.0 is.** 0.2.0 replaces the router's string names with the `routes!` macro from decision 16, which is a breaking change for routing only. It also adds four groups of Tailwind classes from the Planned list in `docs/tailwind-unsupported.md`, none of them breaking:
- **`aspect-*`:** `aspect-square`, `aspect-video` and `aspect-[4/3]`, through GPUI's `aspect_ratio` style.
- **`focus:`:** the plain variant, through GPUI's `.focus(…)` style. `group-focus:` and `peer-focus:` stay unsupported.
- **`group-hover:`:** hover on a parent marked with the `group` class, through GPUI's named groups (`.group(name)`, `group_hover`). `peer-hover:` stays unsupported.
- **`scrollbar-*` width:** `scrollbar-auto`, `scrollbar-thin` and `scrollbar-none`, through GPUI's `scrollbar_width` style, once a check confirms what GPUI draws for each.

Each group leaves `docs/tailwind-unsupported.md` when it's accepted, with tests beside the parser in `tw-core`.

**The macro.** It's shaped like a Vue Router config, and the app names the enum it generates, as `cva!` takes a module name:

```rust
routes! {
    pub enum Page {
        playground: { title: "Showcase" },
        playground_switch: { title: "Switch", redirect: switch_variants, children: {
            switch_variants: {},
        }},
        user: { params: { id } },
    }
}

router::init(Page::Playground, cx);
router::push(Page::PlaygroundSwitch, cx);
router::push(Page::User { id: "7".into() }, cx);
let route = router::current::<Page>(cx);
if route.is_active(Page::PlaygroundSwitch) { /* within the Switch section */ }
```

- **The enum:** each route becomes a variant in CamelCase, as `cva!` names its variants. A route's params become the variant's fields, so a missing or misspelled param is a compile error.
- **Compile-time checks:** the macro rejects duplicate names, a redirect to a route that doesn't exist, a redirect loop, and an initial or redirect target that needs params it can't supply.
- **What `Page` provides:** `Page::title()`, `Page::parent()` and `Page::name()`. The macro also implements a `Routes` trait that the router is generic over, so each app's route type gets its own router global.
- **What goes:** `RouteRecord`, `RouteLocation` and string names. `push`, `replace` and `init` can't fail any more, so they return `()` instead of `Result<_, NoMatch>`, and `NoMatch` goes too. `back`, `forward`, `go` and `bind_keys` stay as they are.
- **The current route:** the old `Route` struct becomes `CurrentRoute<Page>`, holding the route (with its params), `matched` outermost first, and the nearest title. `is_active` and `is_exact_active` take a `Page`, and compare the variant without its params.
- **Where it lives:** the parser and checks go in `tw-core`, beside cva's (decision 10). The expansion goes in `gpui-utils-macros/src/routes_expand.rs`, and the runtime in `gpui-utils/src/router.rs`. Tests sit beside each, with trybuild cases for every rejected config in `src/router.ui/`.

**Steps.** These are the same as 0.1.0's: fmt, clippy and doc clean, every test passing, and the README's routing section rewritten around `routes!`. Then the version goes to 0.2.0 in all three crates; the push cuts its `release-<run number>` and tags `0.2.0`. It's still GitHub only, with no crates.io publish.

## Release 0.2.1

**What 0.2.1 is.** Fixes from reviewing 0.2.0, with no new features:
- **Merged `group-hover:` classes:** they now merge into one `group_hover` call per element. GPUI keeps one group-hover style per element, so before this, each class replaced the one before. A second group name on one element is rejected.
- **One router per app:** `router::init` panics on a second call, since `back`, `forward` and the history keys move one history. The README says so.
- **Bad aspect ratios:** an `aspect-[…]` ratio that isn't a finite number above zero is rejected. Before, `NaN`, `inf` and an overflowing ratio crashed the macro, and an underflowing ratio became a zero ratio.
- **Route names:** `routes!` rejects two names that become the same variant, a Rust keyword as a route name, and a route field given twice.
- **Tests:** `src/tw.test.rs` measures the `aspect-[4/3]` card, and checks the layout space each scrollbar width reserves.

## Decision log

All decided 2026-11-30, agreed by three independent reviews.

1. **Scripts.** Scripts are Node and TypeScript, not Python. The upstream tools are JavaScript, so a script can call the real package and compare its answer with ours, instead of reading recorded snapshots. The Python scripts in `scripts/tw/` are ported to TypeScript.
2. **No generators.** No script writes Rust. Scripts and Rust tests pass only data (class lists, case files, test names), and a Rust test reads that data at run time. Data lives in `target/upstream/<domain>.json`, written by `scripts/<domain>/*.ts` and read through `CARGO_MANIFEST_DIR/../../target/upstream`; a missing file fails the test and names the script to run. The generated cva and Tailwind style tests, their generators, the recorders, and their recorded data are gone.
3. **The rule.** Where we port an upstream's behavior, its cases decide: each case must have the same outcome in ours. Where we only borrow its API, our own tests and a documented scope decide. Every check passes on no difference, minus exceptions listed with a reason.
4. **tw.** A script converts `tw.theme.json` to an `@theme` block, passes it to Tailwind's `__unstable__loadDesignSystem`, and writes every class it knows. A Rust test runs each through our parser (accepted or rejected), and a runtime test in `gpui-utils` applies each accepted class and compares GPUI's computed style with Tailwind's CSS. A second, small list covers what no class list has: each variant with one sample class, and one arbitrary-value sample per utility family. Stacked variants are one listed exception, not checked. Tailwind's rejected classes keep checking that we reject them too. Exceptions stay in `docs/tailwind-unsupported.md`.
5. **cva.** A script runs class-variance-authority 0.7.1's own test file against the real package at run time, with no recorder, and writes each case's config, props and class string as data. A runtime resolver that shares `cva!`'s resolution logic, moved out of the proc-macro crate, resolves the same config and props; a few hand-written tests check the resolver against `cva!` itself. Pass is equal class strings; a mismatch is an exception only with a reason.
6. **tsx.** Each upstream JSX case (swc 1.16.22, Deno 2.9.8's through swc, TypeScript 5.6.3, Vue's babel-plugin-jsx 3.0.0) is compiled by the real compiler with a recording `createElement` into a `{type, props, children}` tree. The tsx parser's test parses the same case into the same shape, through a test-only serializer for the parser's private tree types. Both sides are normalized first (whitespace, `class`/`className`, fragments, `key`/`ref`, components by name). Pass is equal trees, or both rejecting it with the same kind of error. A case written in JavaScript Rust can't lex gets a hand-written Rust version stored as data; one that can't be written in Rust is a "JS-only syntax" exception. Cases about types or Vue directives are compared by name against our trybuild cases.
7. **query.** Coverage, not replay: every TanStack Query v5 test name, taken from vitest's JSON reporter run against a pinned `@tanstack/query-core`, and every exported API name in snake case, maps to one of ours or to an exception listed from the README's differences. This checks what's ported, not that it behaves the same; our hand-written tests on GPUI's executor check behavior.
8. **router.** Vue Router's API by name only, so no upstream cases are checked. Hand-written tests, one or more per public function, and a stated scope in `docs/test-inventory/router.md` of what is supported and what is left out (paths, query, hash, guards).
9. **reactive.** Vue's names over GPUI's keyed state, not a port of Vue's reactivity. Hand-written tests and a stated scope in `docs/test-inventory/reactive.md`.
10. **tw-core.** The tw parser and its tokens move to a plain library crate, `crates/tw-core`, since a proc-macro crate can't be linked: `gpui-utils-macros` depends on it, `gpui-utils` takes it as a dev-dependency for decision 4's CSS check, and decision 5's runtime cva resolver lives beside it. The tsx parser stays in the macros crate, since its comparison is tree-only.
11. **Packages.** Every upstream package is pinned in one `scripts/package.json` with a lockfile: `tailwindcss@4.3.3`, the version the existing Tailwind cases come from. Its design-system API is `__unstable__`; at 4.3.3 it was confirmed on 2026-11-30: `__unstable__loadDesignSystem(css, { base, loadStylesheet })` returns `getClassList()` (23,286 `[class, { modifiers }]` pairs with the default theme), `getVariants()` (88), and `candidatesToCss(classes)`, which gives `null` for an unknown class and CSS that still uses theme variables (`var(--spacing)`); decision 15 says whether to resolve them, `class-variance-authority@0.7.1`, `@swc/core`, `typescript@5.6.3`, `@vue/babel-plugin-jsx@3.0.0` with `@babel/core`, `@tanstack/query-core`, and `vitest`.
12. **Upstream sources.** `scripts/upstream/fetch.ts` fetches each upstream repo's test cases with a shallow, sparse clone (`git clone --depth 1 --filter=blob:none --sparse --branch <tag>`, then `sparse-checkout set <case dirs>`) into `target/upstream-src/<repo>@<tag>/`. Repos, tags and folders are pinned in `scripts/upstream/sources.json` (swc 1.16.22, Deno 2.9.8, TypeScript 5.6.3, Vue core, babel-plugin-jsx 3.0.0, Tailwind), so bumping one is a reviewed one-line change. An existing folder at its pin is reused. Nothing from upstream is committed, and no path outside the repo is read; `~/work/corpus` is retired.
13. **Running.** `vp run check` in `scripts/` fetches the sources, runs every script into `target/upstream/<domain>.json`, then runs `cargo test`. Plain `cargo test` only reads those files, so it works offline once they exist, and the hand-written tests never need them. No `build.rs` fetches or runs Node. Each data file records the upstream version it came from; a missing file, or one whose version differs from its pin, fails the test with a message naming `vp run check`. An upstream test never passes by skipping.
14. **Tests sit beside their code.** As `foo.ts` has `foo.test.ts`, each `foo.rs` gets `foo.test.rs` in the same folder, declared at the end of `foo.rs` as `#[cfg(test)] #[path = "foo.test.rs"] mod tests;`. The tests can then reach private items, and a reader finds a file's tests next to it. The crate has no separate test folder.
    - Macros are tested where they're used: a proc-macro crate can't call its own macros, so `tw!`, `cva!` and `tsx!` tests sit beside the runtime modules in `gpui-utils` (`src/tw.test.rs`, `src/cva.test.rs`, `src/tsx.test.rs`). `gpui-utils/src/lib.rs` gets `extern crate self as gpui_utils;` so the macros' `::gpui_utils::` paths resolve inside the crate.
    - The parsers are tested beside themselves in `tw-core` (`tw/mod.test.rs`, `cva.test.rs`); the tsx parser's tests stay in `gpui-utils-macros/src/tsx.test.rs`.
    - trybuild cases stay as files, since each is its own crate: `src/<domain>.ui/<suite>/` beside the module whose test runs them.
    - The upstream placeholders become `*.upstream.test.rs` beside the code they check (`src/tw.upstream.test.rs`, and so on), so upstream checks read as their own kind.
    - `upstream.rs` and `theme.rs` become `src/test_support.rs`, behind `#[cfg(test)]`.
    - Cost: every domain's tests build into each crate's one unit-test binary, so `cargo test --test <domain>` gives way to `cargo test -p <crate> <domain>::`.
15. **Tailwind's abstraction, not CSS.** `tw!` takes Tailwind's class names for GPUI; it isn't a CSS engine, so a CSS feature behind a class is supported only when it's simple, and otherwise its classes are documented exceptions in `docs/tailwind-unsupported.md`. For decision 4's styles comparison, checked against Tailwind 4.3.3 on 2026-11-30:
    - Theme variables are resolved by Tailwind itself: the design system loads its theme as `@import "tailwindcss/theme.css" theme(inline)`, which writes theme values as literals (`bg-red-500` gives `oklch(63.7% 0.237 25.331)`, `w-4` gives `calc(0.25rem * 4)`). That takes the theme `var()` uses in the class list from 5,082 to none, with no code on our side.
    - `calc()` of plain numbers and lengths (`calc(0.25rem * 4)`, `calc(1.75 / 1.125)`) is evaluated by the comparison: one operator at a time, with `rem` at the theme's size.
    - A `var(--tw-*, fallback)` takes its fallback, as it does when no other class sets that variable.
    - Tailwind's composition variables without a fallback (`--tw-shadow`, `--tw-ring-shadow`, `--tw-gradient-*`, `--tw-mask-*`) need the cascade and `@property` defaults. Classes whose CSS uses them aren't compared by style; they're still checked for acceptance by the class diff, and listed as one exception group per variable family.
16. **Macros only where they earn it.** A macro is used only when it checks something at compile time that plain Rust can't, or generates the types that do the checking. `tw!`, `tw_class!` and `tw_color!` parse class strings; `tsx!` parses markup; `cva!` generates the variant enums and `Props`; `#[derive(Props)]` generates the typed builder. Each turns a mistake that would show at run time into a compile error. The router follows the same rule: a `routes!` macro, shaped like a Vue Router config (`name: { title: ..., redirect: ..., children: { ... } }`), generates an enum the app names from the route names, so `push(Page::PlaygroundSwitch)` is checked, and checks the tree as it compiles (duplicate names, a redirect to a route that doesn't exist, a redirect loop, a param a route doesn't declare). It replaces `RouteRecord` and string names in 0.2.0. The README says why each macro exists.
17. **Only what the README documents.** gpui-utils contains only what its README documents: the helpers and the runtime support their macros expand to. Finished UI widgets belong in the app or component library that uses them. `scrollbar.rs`, `smooth_scroll.rs` and `text_input.rs` were widgets added for components-gpui, so they moved there.
18. **Releases and versions.** These are two systems.
    - **Releases:** a release says a commit passed every check. Each push to `main` that changes more than docs runs the checks and cuts a GitHub release tagged `release-<run number>`, as the `*-utils` repos do. A push is a release, so work is committed locally and pushed only when it's ready to go out.
    - **Versions:** a version says what the API is. The `Cargo.toml` version changes by hand, following semver, only when the API does; before 1.0, a minor bump such as 0.2.0 is a breaking change. The first release carrying a new version is also tagged with the bare version, such as `0.1.0`, without a `v`.
    - **Installing:** users pin a version tag, as the README's install line does (`tag = "0.2.1"`).

