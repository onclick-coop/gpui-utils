# cva tests: coverage of `cva!`

Source: `joe-bell/cva` at tag v0.7.1, read in full: `packages/class-variance-authority/src/index.test.ts` (0.7.1, the version `components` pins) and `packages/cva/src/index.test.ts` (the 1.0.0 beta in the same repo).

## class-variance-authority 0.7.1

Every test was ported as a generated Rust test (281, all passing), from a recorder run over the original file. Under decision 2 in PLAN.md the generated tests, the recorder, and its data were removed; `crates/gpui-utils/src/cva.upstream.test.rs` checks every case again once `vp run check` runs the original file against the real package (decision 5).

The recorded copy of the original file had two changes, which the live run in decision 5 has to keep:
- It imported a recording cva instead of `./`.
- It added two groups at the end that the original doesn't have: "compound variants declaring class and className together" and "unmatched variant values". They pin behavior our port relies on, and are our additions, not cva's.

Cases adapted where typed props can't express the original: the `@ts-expect-error` cases that pass an unknown prop (`aCheekyInvalidProp`) run without it, since an unknown field can't be written. Each is a difference.

## cva 1.0.0 beta

`components` uses 0.7.1, so 1.0 is not ported yet. Its suite:

| Group | Checks | Verdict |
| --- | --- | --- |
| cx | the same `cx` cases as 0.7.1, plus objects of conditions (`{ baz: false }`) | covered by 0.7.1's `cx` cases except object conditions, which `ClassValue` has no form for (port when moving to 1.0) |
| compose | merges two cva components into one taking both sets of props | not ported: 1.0 only |
| cva | the same cases as 0.7.1, written with a config object holding `base` instead of `cva(base, config)`, and with `unset: null` variant values | `cva!` already takes a config object with `base`; the `null` value is `[]` in `cva!` |
| defineConfig, hooks.onComplete | wraps `cva`, `cx`, and `compose` so their output passes through a hook | not ported: 1.0 only |

When `components` moves to cva 1.0, `compose`, object conditions in `cx`, and `defineConfig` get ports, and this suite runs through the same recorder.
