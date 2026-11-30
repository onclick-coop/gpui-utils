# Vue core JSX tests: port plan for `tsx!`

Source: Vue core 3.5.45, read in full for JSX: the five TSX type-test files in `packages-private/dts-test` (`tsx.test-d.tsx`, `functionalComponent.test-d.tsx`, `componentTypeExtensions.test-d.tsx`, `componentInstance.test-d.tsx`, and the TSX cases in `defineComponent.test-d.tsx`), plus the two runtime tests that mention JSX: `runtime-core/__tests__/h.spec.ts` ("support variadic children") and `compiler-core/__tests__/parse.spec.ts` ("should reset inRCDATA state", a template-parser state check).

Vue compiles templates, not JSX; its JSX transform is `babel-plugin-jsx`, covered in `vue-jsx.md`. Core's JSX tests are type tests: each `expectType<JSX.Element>(...)` must type-check, and each `@ts-expect-error` must not.

Status: ported in `crates/gpui-utils/src/tsx.vue_core.test.rs` (6 tests) and `src/tsx.ui/vue_core/` (8 compile-fail cases).

| File | Cases | Verdict | Port |
| --- | --- | --- | --- |
| tsx.test-d | `<div />`, `id`, text children | compile-pass | `elements` |
| tsx.test-d | `class` as undefined, a string, arrays, nested arrays, objects, and `attrs.class` | string: compile-pass; the rest n/a | `class` takes a string, checked by `tw!` at compile time, or a `cva!` applier; runtime class arrays and objects can't be checked, a listed difference |
| tsx.test-d | `class={0}` fails | compile-fail | `class_number` |
| tsx.test-d | `style` objects, arrays, and their errors | n/a | GPUI has no style attribute; styles are classes |
| tsx.test-d | `<div foo="bar" />` fails | compile-fail | `div_unknown_attr` |
| tsx.test-d | `key` and `ref` on any element | n/a | GPUI rebuilds the tree each render, with no keys; a ref is `gpui:track_focus` or an entity |
| tsx.test-d | `onInput` infers its event type | n/a | no native inputs; `onClick` takes GPUI's `ClickEvent`, typed |
| tsx.test-d | Fragment, Teleport, KeepAlive, Suspense, and their prop errors | n/a | `<>...</>` is the fragment; the others are Vue runtime components |
| tsx.test-d | svg `xmlns`, `details name`, `dialog closedby` | n/a | HTML attributes with no GPUI counterpart |
| functionalComponent | `<Foo foo={1} />`; missing, wrong-typed, and unknown props fail | compile-pass and compile-fail | `functional_components`, `missing_required`, `wrong_type`, `unknown_prop` |
| functionalComponent | emits as `onUpdate` props; an unknown emit fails | compile-pass and compile-fail | `functional_components`, `unknown_emit` |
| functionalComponent | `emit(...)` argument checks, runtime `props` and `emits` options, typed slots | n/a | emits are typed callback props, checked as any prop; slots are function-typed props (see `vue-jsx.md`) |
| componentTypeExtensions | global custom props, directives, and components via module augmentation | n/a | Rust has no module augmentation; a component's props struct is the whole contract |
| componentTypeExtensions, defineComponent | required props, wrong types, and unknown props on `defineComponent` components | compile-pass and compile-fail | covered by the functional cases: every component is a function with a props struct |
| defineComponent | camelCase props, boolean shorthand, defaults, mixins and extends | compile-pass | `define_component_props`; mixins and extends are n/a, since a props struct can embed another only by a field |
| defineComponent | `class` on a component (AllowedComponentProps) | compile-pass | a component takes `class` when its props struct declares it |
| defineComponent | `<Parent {...child.$props} />` | compile-pass | `spread_of_props` |
| defineComponent, componentInstance | generic components infer `T`; a missing prop or mismatched `T` fails | compile-pass and compile-fail | `generic_components`, `generic_missing`, `generic_mismatch` |
| componentInstance | `ComponentInstance<typeof Comp>` member types | n/a | no component instances; props are a struct |
| h.spec | `h('div', null, h('span'), h('span'))` variadic children | compile-pass | children as several child nodes, covered across the suites |
| parse.spec | the template parser's RCDATA state reset | n/a | template parsing |
