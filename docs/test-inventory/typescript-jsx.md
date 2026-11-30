# TypeScript JSX conformance: port plan for `tsx!`

Source: TypeScript 5.6.3, the `cases/conformance/jsx/` folder of its test suite, read in full, group by group.
In TypeScript, an intrinsic element's attribute types come from `JSX.IntrinsicElements`; in `tsx!`, a lowercase tag's attributes are the GPUI element's typed attributes, and a capitalized tag's are its props struct.

All 197 files (including the `inline` and `jsxs` directories) were read. The tables have 144 rows, some covering several related files: 44 compile-fail, 31 compile-pass, 16 mixed (both passing and failing forms), 1 runtime, 49 n/a, plus the 32 emit files, which are n/a as emit tests and port two runtime behaviors (whitespace and entities).

The n/a cases come down to a few differences, each to be listed in the README:
- Class components, `ref`, overloads, union and intersection props, index-signature props, literal types, `any`, and dynamic tag names: Rust components are single functions with one props struct.
- Several spreads, or a spread of a different type: struct update takes one value of the same type.
- Namespaced names (`a:b`), custom elements, and the JSX namespace's configuration interfaces.
- Emit modes, pragmas, and module elision.

Status: ported in `crates/gpui-utils/src/tsx.typescript.test.rs` (10 tests: attribute types, optional props, boolean shorthand, `data-*`, keyword-named props, inferred callback parameters, spreads, generic components, explicit type arguments, components rendering nothing, `<` outside markup, closing-tag paths, whitespace and entities) and `src/tsx.ui/typescript/` (14 compile-fail cases, one per kind of error TypeScript reports: wrong type, unknown prop, missing required prop, a callback using a missing member, shorthand on a non-boolean prop, a spread of another type, an unknown element, a component returning a non-element, conflicting generic inference, an unclosed tag, a comma expression, an empty attribute value, and a mismatched fragment close). The children cases are in `src/tsx.test.rs` and `src/tsx.ui/basics/`.

Verdicts: `compile-fail` (a trybuild case that must fail), `compile-pass` (must compile), `runtime` (renders and checks a result), `n/a` (no counterpart, with the reason).

## tsxAttributeResolution (17 files)

| File | Checks | Verdict | Port |
| --- | --- | --- | --- |
| tsxAttributeResolution | declares an intrinsic with typed attributes, no uses | compile-pass | a component with a props struct compiles |
| tsxAttributeResolution1 | right types pass; a wrong type, an unknown attribute, and a missing required one fail; `data-*` always passes; a keyword-named attribute (`var`) works | compile-pass and compile-fail | `<Test1 x={0}/>` passes; `x={"0"}`, `y={0}`, and `<Test2/>` without `reqd` fail; `data-x={true}` passes; `r#type`-style keyword props work |
| tsxAttributeResolution2 | a callback attribute's parameter is inferred from the prop type | compile-fail | `c1={\|x\| x.leng()}` fails because `x: &str` has no `leng`; `x.len()` passes |
| tsxAttributeResolution3 | spreads type-check; a later attribute overrides a spread; extra spread fields are allowed | compile-pass and compile-fail | `{..obj}` must be the props type; `x="ok"` after a spread overrides; a spread of the wrong type fails |
| tsxAttributeResolution4 | a method-typed prop through a spread literal infers its parameter | compile-fail | as 2, through a spread |
| tsxAttributeResolution5 | spreading a generic value constrained to the props type | compile-pass and compile-fail | a generic `T: Into<Props>` spread passes; one without the bound fails; an empty spread missing a required prop fails |
| tsxAttributeResolution6 | boolean shorthand: `<x n/>` is `n={true}`; it fails on a non-boolean prop; a missing required boolean fails | compile-pass and compile-fail | `<Test1 n/>` passes; `<Test1 s/>` on a string prop fails |
| tsxAttributeResolution7 | a declared `data-foo` is type-checked; undeclared `data-*` take any value | compile-pass and compile-fail | `data-testid` takes a string; other `data-*` are accepted and ignored (listed as a difference) |
| tsxAttributeResolution8 | spreading `any` is allowed | n/a | Rust has no `any`; a spread must be the props type |
| tsxAttributeResolution9 | a class component's `props` member types its attributes | compile-fail | a component function's props struct: `foo={0}` on a string prop fails |
| tsxAttributeResolution10 | an index-signature props type `[s: string]: boolean` | n/a | props are a struct with named fields; open-ended maps are not props (difference) |
| tsxAttributeResolution11 | `IntrinsicAttributes` (`ref`) allowed on every component | n/a | no `ref`; GPUI elements take `id` and focus handles instead |
| tsxAttributeResolution12 | a required prop on a class component reached through a module path is enforced | compile-fail | `<test_mod::Test/>` without its required prop fails |
| tsxAttributeResolution13 | a component function with no parameters can be used with no attributes | compile-pass | `fn test() -> impl IntoElement` used as `<Test/>` |
| tsxAttributeResolution14 | props with a required field plus an index signature of `string \| number` | n/a | index signatures (difference); the required field's check is covered by 1 |
| tsxAttributeResolution15 | an unknown prop on a React class component fails; `ref` and `data-*` pass | compile-fail | covered by 1 and 7 |
| tsxAttributeResolution16 | union props: the attributes must satisfy one member | compile-pass | a props enum is not JSX attributes; a component taking alternatives uses an enum-typed prop (difference) |

Requirements so far:
- A capitalized tag calls `name(NameProps { .. })`; each attribute is a field, so unknown, mistyped, and missing required fields are compile errors for free.
- Optional fields fill from `Default`; required fields have no default and must be given.
- A bare attribute is `true`.
- `{..expr}` is struct update syntax; attributes written after it override it, and attributes written before it are an error (TypeScript allows them; Rust's `..` must come last, so `tsx!` rejects them with a clear message, listed as a difference).
- Closure attributes get their parameter types from the field type.
- `data-testid` becomes the test selector; other `data-*` are accepted and dropped.
- Keyword-named props use raw identifiers.

## tsxElementResolution (20 files)

| File | Checks | Verdict | Port |
| --- | --- | --- | --- |
| tsxElementResolution | an intrinsic name wins over a same-named class; path tags (`<Dotted.Name/>`) resolve | compile-pass | lowercase tags are always elements, capitalized always components; `<dotted::Name/>` resolves the path |
| tsxElementResolution1 | a known intrinsic passes; an unknown one fails | compile-fail | `<div/>` passes; `<blink/>` (no GPUI element) fails with "unknown element" |
| tsxElementResolution2 | an index-signature `IntrinsicElements` accepts any tag | n/a | the element set is fixed by `tsx!` |
| tsxElementResolution3 | an index signature types every tag's attributes | n/a | as 2 |
| tsxElementResolution4 | each intrinsic has its own attributes; an attribute another tag has fails | compile-fail | an attribute GPUI's element lacks (`<img path=.../>` vs `<svg path=.../>`) fails |
| tsxElementResolution5 | no `IntrinsicElements` makes intrinsics implicit `any` | n/a | no implicit any |
| tsxElementResolution6 | a same-named variable doesn't make a lowercase tag valid | compile-fail | `let blink = ...; <blink/>` still fails: lowercase tags never resolve to values |
| tsxElementResolution7 | a member path to a value works; a missing member fails | compile-fail | `<my::Other/>` where the path doesn't exist fails |
| tsxElementResolution8 | a component must be callable and return an element; a number variable or a function returning `number` fails | compile-fail | `<Fnum/>` where `fnum` returns `i32` fails: the return must be `impl IntoElement` |
| tsxElementResolution9 | overloads must return object types | n/a | Rust has no overloads |
| tsxElementResolution10 | `ElementClass` requires `render` on class components | n/a | components are functions |
| tsxElementResolution11 | `ElementAttributesProperty` empty: the instance type is the attributes | n/a | class components |
| tsxElementResolution12 | `ElementAttributesProperty` names the props member; types follow it | n/a | class components; prop typing is covered by tsxAttributeResolution |
| tsxElementResolution13 | two `ElementAttributesProperty` members are an error | n/a | configuration of the JSX namespace |
| tsxElementResolution14 | no `IntrinsicElements`: a lowercase value tag is allowed | n/a | lowercase tags are elements only |
| tsxElementResolution15 | as 13, for a class tag | n/a | as 13 |
| tsxElementResolution16 | `noImplicitAny` with no JSX namespace fails | n/a | no implicit any |
| tsxElementResolution17 | the import used by a tag is kept, an unused one elided | n/a | module emit |
| tsxElementResolution18 | an intrinsic with no `IntrinsicElements` under `noImplicitAny` fails | compile-fail | covered by 1 |
| tsxElementResolution19 | the React import is kept for emit | n/a | module emit |

Requirements: a fixed set of lowercase element tags, each with its own typed attributes; capitalized and path tags resolve to functions returning `impl IntoElement`; an unknown tag, a non-component value, or a function returning something else fails to compile.

## tsxSpreadAttributesResolution (17 files)

TypeScript's spreads are structural: any object with compatible fields can be spread, several spreads can mix with attributes, and later ones win. Rust's struct update (`..expr`) takes one value of the same struct type, applied last. So `tsx!` supports one spread of the component's own props type, with explicit attributes overriding it wherever they're written. Several spreads, and spreading a different but compatible type, are differences.

| File | Checks | Verdict | Port |
| --- | --- | --- | --- |
| tsxSpreadAttributesResolution1 | spreading an empty object onto a component with no props | compile-pass | `<Poisoned {..PoisonedProps::default()}/>` |
| tsxSpreadAttributesResolution2 | a spread literal with the right fields passes; an empty spread, a missing prop, boolean shorthand on a string prop, and a wrongly typed spread field fail | compile-pass and compile-fail | each failing form fails: `<Poisoned/>` missing `x`; `<Poisoned x y/>` on string props; a spread with `x: 5` |
| tsxSpreadAttributesResolution3 | spreading an object with exactly the props | compile-pass | `{..props}` of `PoisonedProps` |
| tsxSpreadAttributesResolution4 | spreading a typed value; spreads of `{}`, `any`, a `ref`, and a `data-*` onto a no-props component | compile-pass | the typed spread passes; `any` and `ref` are n/a; `data-prop` passes |
| tsxSpreadAttributesResolution5 | a spread widened to `number` fails a literal type `2` | compile-fail | a spread of a different struct type fails |
| tsxSpreadAttributesResolution6 | a discriminated union prop: `editable={true}` without `onEdit` fails | n/a | union props are an enum-typed prop in Rust (difference) |
| tsxSpreadAttributesResolution7 | spreading values of each union member | n/a | as 6 |
| tsxSpreadAttributesResolution8 | several spreads and attributes merge to cover every required prop | n/a | several spreads (difference); one spread plus attributes is covered by 3 and 10 |
| tsxSpreadAttributesResolution9 | optional props: none, a spread, a spread plus shorthand, an attribute | compile-pass | optional fields default; `{..obj1} y` overrides `y` |
| tsxSpreadAttributesResolution10 | an attribute after a spread is type-checked against the literal type | compile-fail | `{..obj} x={3}` where `x: Option<Two>` fails on the wrong type |
| tsxSpreadAttributesResolution11 | several spreads and attributes in mixed order, later winning | n/a | several spreads (difference) |
| tsxSpreadAttributesResolution12 | the same, with the final merged type wrong | n/a | as 11 |
| tsxSpreadAttributesResolution13 | spreading a parent's wider props into a child that takes fewer | n/a | spreading a different type (difference); `tsx!` needs `From` or explicit fields |
| tsxSpreadAttributesResolution14 | an extra attribute next to a spread fails | compile-fail | an unknown attribute fails, with or without a spread |
| tsxSpreadAttributesResolution15 | attributes plus a spread of another type cover the props | n/a | as 13 |
| tsxSpreadAttributesResolution16 | a spread of another type missing a required prop fails | compile-fail | a spread of another type fails |
| tsxSpreadAttributesResolution17 | spreading a possibly-undefined union onto a no-props component | n/a | no `undefined`; `Option` props are fields, not spreads |

## checkJsx (children and inference, 23 files)

Children are a `children` field on the props struct, typed by the component. `tsx!` passes the written children as a tuple, and a `FromChildren` trait converts it to the field's type: exactly one element into `AnyElement`, any number into `Vec<AnyElement>`, exactly N into `[AnyElement; N]`, and one closure into a render-prop closure type. A component without a `children` field fails to compile when given children, and one whose field has no default fails without them.

| File | Checks | Verdict | Port |
| --- | --- | --- | --- |
| checkJsxChildrenCanBeTupleType | children typed as exactly two nodes: two pass, three fail | compile-pass and compile-fail | `children: [AnyElement; 2]`: two children pass, three fail |
| checkJsxChildrenProperty1 | children as a `children=` attribute, as text, or as one element | compile-pass | `children` attribute, a text child, and one element child each fill `children` |
| checkJsxChildrenProperty2 | missing children fails; children given twice (attribute and body, or spread and body) fails; a function child or a number in a string-or-element slot fails; two children in a single slot fail | compile-fail | each form fails: missing, doubled, wrong type, too many |
| checkJsxChildrenProperty3 | a render-prop child `{user => <h1/>}` infers its parameter | compile-pass | `children: Box<dyn Fn(&User) -> AnyElement>`; `{\|user\| tsx!{<h1>{user.name}</h1>}}` |
| checkJsxChildrenProperty4 | a wrong field in the render prop fails; two render props fail | compile-fail | `user.n_ame` fails; two closures in a single-closure slot fail |
| checkJsxChildrenProperty5 | children typed as a class instance reject an element | n/a | class components |
| checkJsxChildrenProperty6 | one or several element children fill `Element \| Element[]`, whitespace between them ignored | compile-pass | `Vec<AnyElement>` takes one or many; whitespace-only text between elements is dropped |
| checkJsxChildrenProperty7 | whitespace on the same line as elements counts as text and fails an element-only slot | n/a | `tsx!` drops whitespace-only text between tags always (difference: no JSX whitespace rules) |
| checkJsxChildrenProperty8 | the same children pass when strings are allowed | compile-pass | covered by 6 |
| checkJsxChildrenProperty9 | children of intrinsic elements: text, a function child, numbers | compile-pass and compile-fail | text and numbers (`Display`) pass; a closure child of a `div` fails (n/a: React allows it) |
| checkJsxChildrenProperty10 | the same with a custom JSX namespace | compile-pass | covered by 9 |
| checkJsxChildrenProperty11 | identical to 10 | compile-pass | covered by 9 |
| checkJsxChildrenProperty12 | spreading props that include children, with and without body children | n/a | a class component spreading `this.props`; spreads of other types (difference) |
| checkJsxChildrenProperty13 | children given by attribute and body together fails | compile-fail | covered by 2 |
| checkJsxChildrenProperty14 | fragments inside children count by their contents | compile-pass and compile-fail | a fragment child is one element; `<><A/><B/></>` fills a single-element slot, while `<></><A/><B/>` (three children) fails it |
| checkJsxChildrenProperty15 | children given to a component without a `children` prop fail | compile-fail | `<Tag><div/></Tag>` where `TagProps` has no `children` fails |
| checkJsxChildrenProperty16 | a union of props with differently typed render-prop children | n/a | union props (difference) |
| checkJsxGenericTagHasCorrectInferences | a generic component infers its type parameter from attributes | compile-pass and compile-fail | `GenericProps<T> { initial_values: T, next_values: Box<dyn Fn(T) -> T> }`: `T` inferred; a closure returning another type fails |
| checkJsxIntersectionElementPropsType | an intersection props type accepts extra attributes | n/a | intersection types |
| checkJsxNamespaceNamesQuestionableForms | namespaced tag names `a:b` | n/a | no namespaced tags |
| checkJsxSubtleSkipContextSensitiveBug | inference through a generic `Promise` prop | compile-pass | a generic props struct with an async-returning closure field infers `T` |
| checkJsxUnionSFXContextualTypeInferredCorrectly | a union props type infers a callback's parameter | n/a | union props (difference) |

## Function components (tsxStatelessFunctionComponent*, tsxSfc*; 19 files)

Function components are what `tsx!` components are, so most of these port directly. Two TypeScript rules don't carry over:
- Rust has no overloads, so the six overload files are n/a. A component that takes alternative shapes uses one props struct with optional fields, or an enum-typed prop.
- TypeScript exempts hyphenated attribute names (`extra-prop`) from excess-property checks. `tsx!` exempts only `data-*`, which it drops; any other unknown name fails (difference).

| File | Checks | Verdict | Port |
| --- | --- | --- | --- |
| tsxSfcReturnNull | a component returning `null` is valid | compile-pass | a component returning `Option<impl IntoElement>` (`None` renders nothing) |
| tsxSfcReturnNullStrictNullChecks | the same under strict null checks | compile-pass | covered by tsxSfcReturnNull |
| tsxSfcReturnUndefinedStrictNullChecks | returning `undefined` fails | compile-fail | a component returning `()` fails: the return must be an element or an `Option` of one |
| tsxStatelessFunctionComponentOverload1 to 6 | overload resolution by attributes; hyphenated extras; spreads choosing overloads | n/a | no overloads in Rust (difference); the non-overload checks in them (wrong types, missing props, `data-*`) are covered by tsxAttributeResolution |
| tsxStatelessFunctionComponentWithDefaultTypeParameter1 | a generic props type with a default infers from attributes | compile-pass | `fn my_component<T: Into<String>>(props: MyProps<T>)` infers `T` from `values="Hello"` |
| tsxStatelessFunctionComponentWithDefaultTypeParameter2 | a bounded generic rejects a wrongly typed attribute | compile-fail | `values={5}` where `T: AsRef<str>` fails |
| tsxStatelessFunctionComponents1 | a misspelled prop fails; a default-valued prop is optional; a wrong type fails; a hyphenated prop name works; a no-props component rejects attributes; `data-*` passes; spreads of extra fields onto a no-props component pass | compile-pass and compile-fail | `naaame=` fails; a `Default` field is optional; `name={42}` fails; `prop-name` maps to `prop_name`; `<EmptyPropSfc prop1/>` fails; `data-prop` passes; spreading a different type is a difference |
| tsxStatelessFunctionComponents2 | `key` is always valid; `ref` is invalid on function components; `ref` callbacks are typed | compile-pass and compile-fail | `key=` sets the element's id for lists; `ref` is n/a (no refs; GPUI uses focus handles and ids) |
| tsxStatelessFunctionComponents3 | components typed as `StatelessComponent<P>` values (arrow functions) | compile-pass | a component can be a `fn` item or a `let` closure called through a path |
| tsxStatelessFunctionComponentsWithTypeArguments1 | generic components infer `K`, `V`, and callback parameter types from attributes | compile-pass | `component_with_two_attributes(Props { key1, value })` infers both; `select_handler={\|val\| ...}` gets `T` from `values` |
| tsxStatelessFunctionComponentsWithTypeArguments2 | a generic inferred from one attribute rejects a conflicting one | compile-fail | `values={vec![1, 2]}` with `select_handler={\|val: &str\| ...}` fails |
| tsxStatelessFunctionComponentsWithTypeArguments3 | generic overloads | n/a | overloads |
| tsxStatelessFunctionComponentsWithTypeArguments4 | generic overload errors | n/a | overloads |
| tsxStatelessFunctionComponentsWithTypeArguments5 | spreading a generic into a generic component infers its parameter | compile-pass | a generic props struct built from a generic value through `..` |

## Defaults, generics, explicit type arguments, unions, type errors (32 files)

| File | Checks | Verdict | Port |
| --- | --- | --- | --- |
| tsxDefaultAttributesResolution1 | `<C x/>` fills a `boolean` prop | compile-pass | covered by tsxAttributeResolution6 |
| tsxDefaultAttributesResolution2 | `<C x/>` fills a `true` literal prop | n/a | no literal types |
| tsxDefaultAttributesResolution3 | `<C x/>` fails a `false` literal prop | n/a | no literal types |
| tsxGenericAttributesType1 | a higher-order component forwards generic props with a spread, with and without an override | compile-pass | `fn decorator<P>(component: fn(P) -> AnyElement) -> impl Fn(P) -> AnyElement` using `tsx!{<Component {..props}/>}` |
| tsxGenericAttributesType2 | an extra attribute on a generic spread fails | compile-fail | `<Component {..props} y="blah"/>` where `P` has no `y` fails |
| tsxGenericAttributesType3 to 6, 9 | class components forwarding `this.props` with an override | n/a | class components; forwarding is covered by 1 |
| tsxGenericAttributesType7 | a generic component given a generic spread, with an extra attribute | compile-pass | covered by 1 |
| tsxGenericAttributesType8 | a generic component given a generic spread | compile-pass | covered by 1 |
| tsxReactComponentWithDefaultTypeParameter1 | a default type parameter types the props | compile-pass | a generic props struct with a default type parameter |
| tsxReactComponentWithDefaultTypeParameter2 | missing and wrongly typed props against the default | compile-fail | covered by tsxAttributeResolution1 |
| tsxReactComponentWithDefaultTypeParameter3 | a bounded type parameter with missing or wrong props | compile-fail | covered by tsxAttributeResolution1 |
| tsxSpreadChildren | `{...array}` spread into children | runtime | `{items.iter().map(...)}` children render each item |
| tsxSpreadChildrenInvalidType | spreading a single element as children fails | compile-fail | a non-iterator in a spread-children position fails |
| tsxSpreadInvalidType | spreading `never`, `null`, `undefined` onto an element | n/a | no such values |
| tsxTypeArgumentResolution | explicit type arguments on tags; too many, too few, or wrong ones fail | compile-pass and compile-fail | `<MyComp::<Prop> a={10} b="hi"/>` passes; `<MyComp::<Prop, Prop>/>` and a type that doesn't match the attributes fail |
| tsxTypeErrors | a misspelled element attribute, a wrongly typed element attribute, a misspelled element, a nested object prop of the wrong type | compile-fail | `<img srce=.../>`, `<div id={thing}/>` with a struct, `<imag/>`, and `pt={Point { x: 4, y: "oops" }}` each fail |
| tsxUnionElementType1 to 6 | a tag whose value is one of two components (`SFC1 \|\| SFC2`) | n/a | a tag names one function; a union of components is a difference |
| tsxUnionTypeComponent1 | a component passed as a prop and rendered | compile-pass | a prop of type `fn() -> AnyElement` rendered with `<props.any_component/>` or `{(props.any_component)()}` |
| tsxUnionTypeComponent2 | a tag whose value is a number fails | compile-fail | covered by tsxElementResolution8 |

Requirements: generic components with inferred and explicit (`::<T>`) type arguments; higher-order components forwarding a generic props value; components passed as props; nested struct props checked like any field.

## Parser cases (17 files)

A Rust macro receives Rust tokens, not raw text, but since Rust 1.88 it can read each token's source text, line, and column (`Span::source_text`, `Span::line`, `Span::column`). So `tsx!` rebuilds each bare text run exactly as written and applies JSX's rules to it (see `swc-jsx.md`):
- Spacing follows JSX: a single line keeps its whitespace, lines are trimmed and joined with one space, whitespace-only lines drop.
- HTML entities (`&amp;`, `&nbsp;`, `&#123;`) decode in bare text and in attribute strings.
- Comments are Rust comments and never reach the macro, so `{/* comment */}` children vanish, matching JSX.
- Text must still tokenize as Rust before the macro runs: an apostrophe (`don't`), an unmatched brace, or `7x` needs a string literal, `<div>"don't"</div>` (difference).

| File | Checks | Verdict | Port |
| --- | --- | --- | --- |
| jsxEsprimaFbTestSuite | valid forms: self-closing, nested, expressions, ternary children, empty and comment-only expressions, member tags, spreads before and after attributes, unicode tag names, element-valued attributes, entities, whitespace-only children | compile-pass | each form that tokenizes as Rust: `<a/>`, `<a>{value}<b><c/></b></a>`, `b={if x { tsx!{<c/>} } else { tsx!{<d/>} }}`, `<a>{}</a>` as no child, `<a::b></a::b>`, `{..props}`; namespaced `n:a` and bare entities are n/a |
| jsxInvalidEsprimaTestSuite | 31 malformed forms: stray closers, mismatched tags, unterminated strings, bad member names, missing attribute values, commas between attributes, stray braces | compile-fail | each one that tokenizes fails with a `tsx!` parse error naming the problem: `<a></b>` "expected </a>", `<a b=d/>` "attribute values are string literals or {expr}", `<span class="a", id="b"/>`, `<div {props}/>` "expected {..spread}", `<a>}</a>`; forms that don't tokenize as Rust (`<a foo="bar;`) are rejected by rustc first |
| jsxReactTestSuite | React's transform suite: text, children expressions, nested components, multi-line attribute expressions, comments in children and attributes, entities, member tags, spreads mixed with attributes, hyphenated tag names, keyword-named attributes | compile-pass and runtime | each tokenizable form renders as expected; `<font-face/>` and `<x-component/>` (custom elements) fail as unknown elements |
| jsxParsingError1 | a comma expression as an attribute value is a parse error | compile-fail | `class={class1, class2}` fails: one expression per attribute |
| jsxParsingError2 | the error names the innermost unclosed tag | compile-fail | `<div><span></div>` reports "expected </span>" at the `</div>` |
| jsxParsingError3 | stray `}` and `>` in text | compile-fail | `<div>}</div>` cannot tokenize; `<div>></div>` fails in `tsx!` |
| jsxParsingError4 | reserved words as hyphenated or plain tag names (`public-foo`, `public`) | compile-fail | an unknown lowercase tag fails |
| jsxParsingErrorImmediateSpreadInAttributeValue | `a={...a}` is a parse error | compile-fail | `a={..a}` fails: a spread is only valid as an attribute of its own |
| tsxParseTests1 | deep nesting | compile-pass | nested `div` and `span` render |
| tsxParseTests2 | a comment inside a closing-tag-first form | compile-fail | `</div>` with no opening tag fails |
| tsxOpeningClosingNames | the closing tag may space its member path differently | compile-pass | `<a::b::C>foo</a :: b :: C>` matches (Rust tokens ignore spacing) |
| tsxFragmentErrors | a fragment closed by a tag, and an unclosed fragment | compile-fail | `<>hi</div>` and `<>eof` each fail |
| tsxAttributeErrors | wrongly typed intrinsic attributes, directly and through a spread | compile-fail | `<div tab_index={"x"}/>`-style mistyped element attributes fail |
| tsxAttributeInvalidNames | attribute names starting with a digit or `-` | compile-fail | rejected by tokenization or by `tsx!` |
| tsxErrorRecovery1 | an unclosed expression inside an element; errors don't spread past it | compile-fail | one error, at the unclosed brace |
| tsxErrorRecovery2 | two top-level elements without a fragment | compile-fail | `tsx!{<div/><div/>}` fails: "wrap several elements in <>...</>" |
| tsxErrorRecovery3 | the same, in another emit mode | compile-fail | covered by 2 |

## Remaining semantic cases (22 files)

| File | Checks | Verdict | Port |
| --- | --- | --- | --- |
| tsxDynamicTagName1 | a capitalized variable holding a tag string | n/a | tags are resolved at compile time; a dynamic tag is a difference |
| tsxDynamicTagName2 | a lowercase variable is looked up as an intrinsic and fails | compile-fail | covered by tsxElementResolution6 |
| tsxDynamicTagName3, 4 | a string literal type naming an intrinsic | n/a | dynamic tags |
| tsxDynamicTagName5, 8, 9 | `<this._tagName/>` | n/a | dynamic tags |
| tsxDynamicTagName6 | `<t.tag/>` where `t.tag` is a string | n/a | dynamic tags |
| tsxDynamicTagName7 | `<this/>` fails | compile-fail | `<self/>` fails: `self` is not a component path |
| tsxIntrinsicAttributeErrors | `IntrinsicAttributes` (`key`) and `IntrinsicClassAttributes` (`ref`) on a class tag | n/a | class components; `key` is covered by tsxStatelessFunctionComponents2 |
| tsxLibraryManagedAttributes | `defaultProps` and `propTypes` make props optional or required | compile-pass and compile-fail | a field with `#[default]` (via `Default`) is optional, one without is required; `bat="ohno"` fails; `bar={None}` passes for an `Option` field, `baz={None}` fails for a `String` one |
| tsxNamespacedAttributeName1, 2 | `a:b` attribute names | n/a | no namespaced names |
| tsxNamespacedTagName1, 2 | `svg:path` tag names | n/a | no namespaced names |
| tsxInArrowFunction | an element inside a closure child | compile-pass | `<div>{\|\| tsx!{<div/>}}</div>` where the closure is a render prop; a closure child of `div` itself is not supported (covered by checkJsxChildrenProperty9) |
| tsxCorrectlyParseLessThanComparison1 | `<` comparisons near JSX are not tags | compile-pass | `if id < 1 { tsx!{<div/>} }`: `<` outside `tsx!` is plain Rust |
| jsxSpreadOverwritesAttributeStrict | an attribute written before a spread that always sets it is an error; one the spread may not set is allowed | compile-fail | an attribute before `{..spread}` fails with "write attributes after the spread", which is stricter than TypeScript (difference) |
| jsxAttributeInitializer | an element as an attribute value without braces, and an empty attribute value | compile-pass and compile-fail | `attr=<div/>` passes as an element-typed prop; `attr=` with nothing fails |
| jsxCheckJsxNoTypeArgumentsAllowed | type arguments on tags are an error in `.js` files | n/a | JavaScript checking |
| jsxAndTypeAssertion | `<T>x` type assertions vs tags in `.tsx` | n/a | TypeScript's angle-bracket assertions |
| unicodeEscapesInJsxtags | unicode escapes in tag and attribute names are errors | n/a | Rust identifiers have no escapes |
| tsxNoJsx | JSX in a file with no JSX namespace | n/a | configuration |

## Emit cases (32 files, and the inline and jsxs directories)

These check the JavaScript TypeScript writes for each `--jsx` mode: `preserve`, `react`, `react-jsx`, and `react-jsxdev`. They also check comment emission, entity decoding in output, whitespace rules, and module import elision. `tsx!` writes Rust calls, so these are n/a as emit tests. The two behaviors they fix that a reader sees are ported:
- Whitespace: text children trim leading and trailing whitespace on lines, and lines are joined by single spaces (tsxReactEmitWhitespace, tsxReactEmitWhitespace2). Runtime tests check each case's text.
- Entities: `&amp;` and `&nbsp;` decode in string literals (tsxReactEmitEntities). A runtime test checks the decoded text.

Files: commentEmittingInPreserveJsx1, correctlyMarkAliasAsReferences1 to 4, tsxEmit1 to 3, tsxEmitSpreadAttribute, tsxExternalModuleEmit1 and 2, tsxFragmentPreserveEmit, tsxFragmentReactEmit, tsxPreserveEmit1 to 3, tsxReactEmit1 to 8, tsxReactEmitEntities, tsxReactEmitNesting, tsxReactEmitSpreadAttribute, tsxReactEmitWhitespace and 2, tsxTypeArgumentsJsxPreserveOutput, jsxUnclosedParserRecovery, and the `inline` and `jsxs` directories (import sources and the automatic runtime).

Whitespace detail from tsxReactEmitWhitespace: JSX keeps spaces inside a line (`<div>  3  </div>` emits `"  3  "`) and drops whitespace-only lines. `tsx!` reads the source text, so each of that file's cases ports as a runtime test with the same expected text. jsxUnclosedParserRecovery's unclosed tags (`<diddy`, `<diddy/`, `<diddy bananas="please"`) are compile-fail cases, each reporting the unclosed tag.
