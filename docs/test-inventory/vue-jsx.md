# Vue JSX tests: port plan for `tsx!`

Source: `vuejs/babel-plugin-jsx` 3.0.0, `packages/babel-plugin-jsx/test/`, read in full: `index.test.tsx`, `v-model.test.tsx`, `v-models.test.tsx`, `snapshot.test.ts` (with its snapshots), and `resolve-type.test.tsx`.

Status: ported in `crates/gpui-utils/src/tsx.vue.test.rs` (12 tests): rendering, attrs, fragments, nested components, class merging, spread children, slots with and without default, spread props, stored elements, state after a click (with `v-show` as a conditional class), and the named-model and modifier cases in their compiled form. The `input`, `select`, `textarea`, and checkbox `v-model` cases wait on those components; they port the same way once they exist.

Verdicts:
- `runtime`: a Rust test renders the `tsx!` output in GPUI's test harness and checks the same result.
- `compile-fail`: a trybuild case that must fail to compile.
- `n/a`: no GPUI counterpart, with the reason. These also go in the README's Differences.

Babel's snapshot tests check the emitted JavaScript. `tsx!` emits Rust, so a snapshot test ports as a test of the behavior that output has, not of its text.

## index.test.tsx

| Test | Checks | Verdict | Port |
| --- | --- | --- | --- |
| should render with render function | `<div>123</div>` from a render function shows its text | runtime | `tsx!{<div>123</div>}` renders "123" |
| should render with setup | the same from a setup-returned render function | runtime | a function component using `reactive()` returns `tsx!{<div>123</div>}` |
| Extracts attrs | `id="hi"` reaches the element | runtime | `id="hi"` becomes the element id, found by `debug_bounds("hi")` |
| Binds attrs | `{id}` child renders the variable | runtime | `{id}` child text |
| should not fallthrough with inheritAttrs: false | a component that declares no `class` prop ignores a parent's `class` | compile-fail | an attribute a component's props struct lacks fails to compile; typed props have no fallthrough |
| Fragment | `<>...</>` renders its children in order | runtime | fragment yields both children in order |
| nested component | `<A.B />` member-expression tags | runtime | `<a::B/>` path tags call `a::b(...)` |
| xlink:href | namespaced SVG attribute | n/a | GPUI's `svg()` takes a path, not SVG attributes |
| Merge class | `class="a"` merged with a spread `class` | runtime | two class sources apply in order, later wins per property |
| Merge style | spreads merge `style`, later wins | runtime | `style={...}` refinements merge in order |
| JSXSpreadChild | `{[...a]}` renders each item | runtime | `{iter}` child of strings renders each |
| domProps input[value] | `value` on input | n/a | no native inputs in GPUI; a text field component takes `value` as a prop |
| domProps input[checked] | `checked` on input | n/a | as above, a checkbox component prop |
| domProps option[selected] | `selected` on option | n/a | no native select |
| domProps video[muted] | `muted` on video | n/a | no video element |
| Spread (single object expression) | `{...props}` onto an element | runtime | `{..props}` spreads a props struct into a component |
| Spread (mixed) | spread, then explicit attrs and handlers; both click handlers run | runtime | explicit props after a spread override it; `on_click` composes |
| empty string | `title=""` kept | runtime | an empty string attribute is passed, not dropped |

## index.test.tsx: directives

| Test | Checks | Verdict | Port |
| --- | --- | --- | --- |
| vHtml | `v-html` sets inner HTML | n/a | GPUI renders no HTML |
| vText | `v-text` sets text | runtime | `v-text={text}` sets the element's only child to the text |

## index.test.tsx: slots

| Test | Checks | Verdict | Port |
| --- | --- | --- | --- |
| with default | `v-slots` named slot plus default children | runtime | slots are props of function type; children are the `children` prop |
| without default | only a named slot | runtime | as above, no children |

## index.test.tsx: PatchFlags

| Test | Checks | Verdict | Port |
| --- | --- | --- | --- |
| static | static nodes get no patch flag | n/a | GPUI rebuilds the tree each render; there is no patching to flag |
| props | `v-show` hides after a click | runtime | `v-show={visible}` hides the element; a click handler that clears it hides it |
| #728 template literal is dynamic | `value={String(foo)}` updates after click | runtime | a prop from state updates after the handler changes it |
| full props | spread from reactive state updates classes | runtime | classes from state update after a click |

## index.test.tsx: variables outside slots, reassign, object slots

| Test | Checks | Verdict | Port |
| --- | --- | --- | --- |
| internal | state captured inside slot content updates | runtime | a child built from state shows the new value after the click |
| forwarded | the same with the element built before the parent | runtime | as above, element built into a `let` first |
| reassign variable as component | an element value stored and rendered later | runtime | a `tsx!` value stored in a variable renders as a child |
| single expression, variable | an object of slot functions as children | runtime | slots passed as a slots struct |
| single expression, object literal (twice in the file) | the same with a literal | runtime | slots struct literal |
| single expression, non-literal value | a call result as default slot | runtime | `{f()}` child |
| single expression, function expression | `{() => 'foo'}` as default slot | runtime | a closure child renders its result |
| single expression, function expression variable | a function variable as default slot | runtime | as above, via a variable |
| single expression, array map expression | `data.map(item => <A>...)` | runtime | `{data.iter().map(\|item\| tsx!{...})}` |
| xx | a map whose items pass a slot function | runtime | as above with closure children |

## v-model.test.tsx

`tsx!` has no `v-model` sugar. Each case ports in the form Vue compiles it to: the value prop plus an `onUpdate*` callback (`v-model:value={x}` is `value={x} onUpdateValue={...}`), with the callback updating the owning entity explicitly. Modifiers become a modifiers prop the component reads.

| Test | Checks | Verdict | Port |
| --- | --- | --- | --- |
| input[type="checkbox"] | two-way binding of a checkbox | runtime | `<Checkbox v-model:checked={state.test}/>`: state change updates it, click writes back |
| input[type="radio"] | radio group binding | runtime | a radio component's `v-model` with values |
| select with value bindings | select binding, number values | runtime | a select component's `v-model`, typed value |
| textarea both ways | textarea binding | runtime | a text area component's `v-model` |
| input[type="text"] both ways | text input binding | runtime | a text field component's `v-model` |
| .lazy modifier | updates on change, not input | runtime | `v-model_lazy` passes a `lazy` modifier the component reads |
| dynamic type | `type={...}` with `v-model` | n/a | native input types; our components are distinct types |
| underscore modifier | `v-model_lazy` | runtime | as `.lazy` |
| underscore modifier in custom component | `modelModifiers.double` reaches the child | runtime | modifiers pass as a typed modifiers prop |
| Named model | `v-model:value` binds `value` and `update:value` | runtime | `v-model:value={x}` passes `value` and `on_update_value` |
| named model with modifier | `v-model:value_double` | runtime | `value_modifiers` prop |

## v-models.test.tsx

| Test | Checks | Verdict | Port |
| --- | --- | --- | --- |
| single value binding | `v-models={[[foo, 'foo']]}` | runtime | equivalent to `v-model:foo`; `tsx!` may support only the `v-model:x` form, which is listed as a difference |
| multiple values binding | two bindings | runtime | two `v-model:x` attributes |
| modifier | binding with modifiers | runtime | `v-model:foo_double` |

## snapshot.test.ts

Each snapshot fixes Babel's emitted JavaScript; we port the behavior.

| Test | Verdict | Port |
| --- | --- | --- |
| input[type="checkbox"], input[type="radio"], select, textarea, input[type="text"], dynamic type in input | runtime | covered by the v-model tests above |
| v-show | runtime | `v-show` hides via `display: none` (GPUI `.invisible()` or not laid out; see Differences) |
| .lazy modifier | runtime | covered above |
| custom directive (`vCus`) | n/a | Vue directives hook the DOM lifecycle; GPUI has no directive system |
| vHtml | n/a | no HTML |
| vText | runtime | covered above |
| Without props | runtime | `<a>a</a>` with no attributes |
| MereProps Order | runtime | attribute, spread, then attribute: later wins |
| Merge class/style attributes into array | runtime | several `class` and `style` attributes apply in order |
| single no need for a mergeProps call | runtime | a lone spread |
| keep `import * as Vue`, merged specifiers, Without JSX, `@jsx` pragma, named and namespace `KeepAlive` | n/a | JavaScript import handling and pragmas; Rust paths resolve normally |
| reassign variable as component | runtime | covered above |
| custom directive (array forms) | n/a | no directives |
| directive in scope | n/a | no directives |
| vModels | runtime | covered by v-models |
| use "model" as the prop name | runtime | `v-model:model` |
| v-model target value support variable | n/a | a dynamic model name; typed props need the name at compile time |
| using v-slots without children | runtime | slots alone |
| TemplateLiteral prop and event co-usage | runtime | covered by #728 |
| override props single, multiple (`mergeProps: false`) | runtime | spread then explicit props, with no merging of class or style |
| passing object slots: multiple expressions, function expression, non-literal runtime check, no directive in slot, directive in slot, directive in slot in scope | runtime, except directive cases n/a | slot children forms |
| disable object slot syntax (defaultSlot) | n/a | a plugin option; `tsx!` has one slot syntax |
| set pragma to custom | n/a | plugin option |
| isCustomElement | n/a | custom elements are a DOM concept |
| _Fragment already imported | runtime | fragments |

## resolve-type.test.tsx

| Test | Checks | Verdict | Port |
| --- | --- | --- | --- |
| runtime props basic | a TypeScript props interface becomes runtime props | compile-pass | a props struct is the component's type; optional fields use `Option` or `Default` |

## What this asks of `tsx!`

- Elements, fragments, text and expression children, iterators of children, and stored elements as children.
- `id`, `class`, and `style` attributes, with several class and style sources applying in order.
- Components called with typed props structs; unknown props fail to compile; `{..spread}` of a props struct; explicit props after a spread win.
- Function-typed props for slots, and a `children` prop.
- Two-way bindings as a value prop plus an `onUpdate*` callback, which is what Vue compiles `v-model:x` to; no `v-model` sugar.
- `v-show` and `v-text`.
- `reactive()` state that re-renders on change.
