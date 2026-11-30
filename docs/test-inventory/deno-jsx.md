# Deno JSX tests: port plan for `tsx!`

Source: Deno 2.9.8, read in full: every JSX and TSX file in its test suite's `specs/run`, `specs/check`, and `testdata/jsx` folders, and the JSX cases in its `unit/lint_plugin_test.ts`. Deno's own JSX handling is swc's transform plus TypeScript's checker, so its tests check configuration rather than JSX semantics: which runtime module JSX imports, how `jsxImportSource` resolves through import maps, scopes, and `package.json`, precompile mode, and that type checking runs or is skipped.

Status: ported in `crates/gpui-utils/src/tsx.swc.test.rs` (`component_without_props` and `deno_forms`); the rest is module loading and runtime configuration, n/a for `tsx!`.

| Test | Checks | Verdict | Port |
| --- | --- | --- | --- |
| run/_046_tsx, run/_047_jsx | a no-props component `<View />` is called with `props: null` and no children | runtime | `<View/>` calls `view(ViewProps::default())` with no children |
| run/_048_media_types_jsx | JSX and TSX modules load under each media type | n/a | module loading |
| run/jsx_import_source (and its jsx, jsx_precompile, and import-map files) | `@jsxImportSource` pragmas, config, import maps, dev runtime, precompile, and skipped elements choose the runtime module | n/a | `tsx!` has one expansion; no runtime module to choose |
| run/jsx_import_source_scoped | import-map scopes for the runtime | n/a | as above |
| run/jsx_frag_pragma_null_with_import_source | `@jsxFrag` with the automatic runtime is an error | n/a | pragmas |
| run/jsx_import_from_ts | a TS module imports a JSX component | n/a | modules; a component function used across Rust modules is ordinary |
| run/import_data_url_jsx, run/import_blob_url_jsx | JSX from data and blob URLs renders `<div>Hello Deno!</div>` | n/a | module loading; the render itself is covered by text children |
| run/package_json_type/commonjs/jsx | JSX in CommonJS: `<div /> != null` | n/a | module format; an element value exists |
| run/tsx_imports, run/sloppy_imports, run/config_json_import | TSX modules resolve by extension | n/a | module resolution |
| check/jsx_automatic_no_explicit_import_source | `react-jsx` with no import source checks | n/a | configuration |
| check/jsx_not_checked | JSX files aren't type-checked, only TS ones | n/a | checking configuration; `tsx!` is always type-checked by rustc |
| check/jsx_import_source_types, _types_config, _with_tsconfig, _not_in_graph, _different_per_member, check_jsximportsource_importmap_config | which types package types JSX | n/a | configuration |
| testdata/jsx | the runtime stubs the specs import | n/a | fixtures for the above |
| unit/lint_plugin_test.ts, JSXElement and JSXFragment | the lint plugin's AST for `<div />`, `<div></div>`, `<div a></div>`, `<div a="b" />`, `<div a={2} />`, `<div>foo{2}</div>`, `<a.b />`, `<div a:b={2} />`, `<Foo />`, `<Foo<T> />`, `<></>`, `<>foo{2}</>` | compile-pass | each form (with `a::b`, `Foo::<T>`, and the namespaced `a:b` as n/a) parses in `tsx!`; its own AST shape is not part of `tsx!` |

Only the two `run/_046` and `run/_047` cases bring new behavior: a component with no attributes gets its default props. Everything else is covered by the Vue, TypeScript, and swc plans, or is configuration `tsx!` doesn't have.
