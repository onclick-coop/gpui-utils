# gpui-utils

Typed helpers for [GPUI](https://www.gpui.rs), inspired by the web tools a UI port comes from. None of them is a one-to-one port; each takes what fits GPUI:

- Styling inspired by Tailwind CSS, with `tw!`, `tw_class!` and `tw_color!`;
- Variants inspired by class-variance-authority, with `cva!`;
- Markup inspired by TSX, with `tsx!` and `#[derive(Props)]`;
- Data fetching inspired by TanStack Query, in `query`;
- Routing and refs inspired by Vue Router and Vue's `ref()`, in `router` and `reactive`.

Classes, variants and props are checked at compile time, so a typo is a compile error.

## Why

gpui-utils makes it practical to port an existing web codebase to GPUI. A React or Vue app built with Tailwind and class-variance-authority can keep:
- its class strings and variant configs;
- its component markup;
- its query keys and route names.

A port then reads like its `.tsx` or `.vue` original, and can be checked against it. Writing every view from scratch in GPUI's builder API isn't needed.

It also makes a UI easier to read and audit. A class string, a variant config or a block of markup says what a view looks like in one place. The same view written with GPUI's builder chain spreads it across many method calls. GPUI's builder API is fine for small projects; these helpers pay off as a codebase grows and more people need to read it.

And the interfaces are familiar. Tailwind, class-variance-authority, TSX, TanStack Query and Vue Router are already widely known, so most people start with an interface they've used before instead of learning a new one. That makes onboarding faster, and code written by a web developer reads the way they expect.

Each helper follows its tool's names and behavior closely, and its tests are ported from that tool's own suite. Ported code behaves as it did on the web wherever GPUI can do the same. Where GPUI can't, the gap is a compile error or a documented exception.

## Tested on

gpui-utils is built and tested against `gpui-pre` 0.3.12. It runs on desktop, and on mobile through [Onclick's fork](https://github.com/onclick-coop/gpui-mobile) of [gpui-mobile](https://github.com/itsbalamurali/gpui-mobile), which pins the same `gpui-pre`.

```toml
[dependencies]
gpui-utils = { git = "https://github.com/onclick-coop/gpui-utils", tag = "release-7" }
```

## Styling, inspired by Tailwind CSS

```rust
use gpui::{div, prelude::*};
use gpui_utils::{tw, tw_color};

let row = tw!(div(), "flex items-center gap-3 rounded-lg bg-zinc-900 px-4 py-2 hover:bg-zinc-800 md:gap-6");
let accent = tw_color!("lavender-300");
```

Values come from your crate's `tw.theme.json`, so class names and sizes are your app's own. State variants (`hover:`, `focus:`, `focus-visible:`), `group` with `group-hover:` on its children, and breakpoints (`sm:` to `2xl:`, `max-*:`) are supported, as are `aspect-*` ratios and the `scrollbar-none`, `scrollbar-thin` and `scrollbar-auto` widths. `group` and `group-hover:` style an element, so they work in `tw!` and `tsx!` but not inside a `cva!` config.

### Tailwind as the abstraction, not CSS

Tailwind is here because it's a good vocabulary for styling. Its class names are small, composable, and widely known, and they already describe most UI in plain words: `flex`, `gap-3`, `rounded-lg`, `hover:bg-zinc-800`. A port keeps the original's class strings as written, so its styling can be audited for parity with the web version.

So `tw!` adopts Tailwind's naming and leaves the browser behind. There's no stylesheet, cascade or selector engine. Each class compiles straight to GPUI style calls, with values from your theme, before your app runs. That keeps styling fast, typed, and predictable, and it sets the boundary for what's supported: a class is in when it maps cleanly onto something GPUI can draw.

Features that only make sense inside a browser stay out, and each rejection is a compile error. That covers the cascade, selector variants like `group-hover:`, and viewport units. Every one is listed with its reason in [`docs/tailwind-unsupported.md`](docs/tailwind-unsupported.md). That list isn't fixed: support grows as GPUI does, and as more of CSS turns out to map simply.

## Variants, inspired by class-variance-authority

```rust
use gpui_utils::cva::{Prop, cva};

cva! {
    #[tailwind]
    pub mod button {
        base: ["flex items-center rounded-md"],
        variants: {
            intent: { primary: ["bg-blue-600 text-white"], ghost: ["text-zinc-300"] },
            size: { sm: ["h-8 px-3"], lg: ["h-11 px-6"] },
        },
        default_variants: { intent: primary, size: sm },
    }
}

let props = button::Props { size: Prop::Is(button::Size::Lg), ..Default::default() };
let styled = button::apply(div(), &props);
```

Inspired by class-variance-authority 0.7.1: the same config shape, with classes resolved in the same order. Unlike cva, each variant becomes an enum, so a wrong variant or value is a compile error, as TypeScript's `VariantProps` makes it, and `#[tailwind]` configs style GPUI elements directly.

## Markup, inspired by TSX

```rust
use gpui_utils::{Props, tsx};

#[derive(Props)]
pub struct BadgeProps {
    #[prop(into)]
    label: SharedString,
    #[prop(default)]
    active: bool,
}

let view = tsx! {
    <div class="flex items-center gap-4" role="group">
        <span class="text-sm text-zinc-100">Email notifications</span>
        <Badge label="New" active />
        {..rows}
    </div>
};
```

Inspired by TSX, and checked against the JSX cases of swc, TypeScript, Deno and Vue. It expands to GPUI builder calls, not React elements. Lowercase tags are GPUI elements, and `class` compiles through `tw!`. A capitalized tag calls a component through its `#[derive(Props)]` builder. A missing, repeated, unknown or wrongly typed prop is a compile error.

## Query, inspired by TanStack Query

```rust
use gpui_utils::query::{MutationOptions, QueryClient, QueryKey, QueryOptions, UseMutation, UseQuery, use_mutation, use_query};
use gpui_utils::{query_key, query_prefix};

fn todos_key() -> QueryKey<Vec<Todo>, ApiError> {
    query_key!["todos"]
}

struct Todos {
    todos: UseQuery<Vec<Todo>, ApiError, usize>,
    add: UseMutation<String, Todo, ApiError>,
}

impl Todos {
    fn new(client: &QueryClient, cx: &mut Context<Self>) -> Self {
        let todos = use_query(
            client,
            QueryOptions::new(todos_key(), |_cx| async { fetch_todos().await })
                .stale_time(Duration::from_secs(30))
                .select(|todos| todos.len()),
            cx,
        );
        let add = use_mutation(
            client,
            MutationOptions::new(|title: String, _cx| async move { post_todo(title).await })
                .on_success(|_todo, _title, _context, cx| drop(cx.client.invalidate_queries(query_prefix!["todos"]))),
            cx,
        );
        Self { todos, add }
    }
}

impl Render for Todos {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let result = self.todos.read(cx);
        div().child(match (&result.data, &result.error) {
            (Some(count), _) => format!("{count} todos"),
            (None, Some(error)) => format!("error: {error:?}"),
            (None, None) => "loading".to_string(),
        })
    }
}
```

Inspired by TanStack Query v5, not a port of it. It follows TanStack's names in snake_case and much of its behavior: query keys typed by their data, stale times, `select`, mutations that invalidate by key prefix, retries, and refetching. It runs on GPUI's executor, not a browser, and some of TanStack's features aren't here, such as infinite queries, hydration and persisters. It's behind the `query` feature, which is on by default. [`src/query/README.md`](crates/gpui-utils/src/query/README.md) lists the differences from TanStack.

## Routing, inspired by Vue Router

```rust
use gpui_utils::{router, routes};

routes! {
    pub enum Page {
        playground: { title: "Showcase" },
        playground_switch: { title: "Switch", redirect: switch_variants, children: {
            switch_variants: {},
        }},
        user: { title: "User", params: { id } },
    }
}

router::init(Page::Playground, cx);

router::push(Page::PlaygroundSwitch, cx);              // router.push({ name: 'playground_switch' })
router::push(Page::User { id: "7".into() }, cx);       // with params
router::back(cx);

let route = router::current::<Page>(cx);               // useRoute()
if route.is_active(Page::PlaygroundSwitch) { /* within the Switch section */ }
```

Inspired by Vue Router, not a port of it: routes are found by name, not by URL. `routes!` takes a config shaped like Vue Router's and generates an enum with a variant per route, in CamelCase, with its params as fields. A misspelled route or param is a compile error, and so is a name used twice, a redirect to a route that doesn't exist or needs params, or a redirect loop.

An app has one router and one route type, so `router::init` runs once; a second call panics. Like Vue Router, it has titles, redirects, nested routes and params over one shared history, and a view that observes `router::router::<Page>(cx)` renders again on every navigation. Unlike it, there are no paths, query strings or hashes, since a GPUI app has no address bar.

## Refs, inspired by Vue

```rust
use gpui_utils::reactive::use_ref;

fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let count = use_ref(window, cx, || 0);
    tsx! {
        <button onClick={move |_, _, cx| count.update(cx, |n| *n += 1)}>
            {count.get(cx).to_string()}
        </button>
    }
}
```

Inspired by Vue's `ref()` and `reactive()`, not a port of Vue's reactivity. `use_ref` keeps a value in GPUI's element state across renders, and `reactive` does the same for a whole struct. Every `set` or `update` renders the view again, as assigning to a Vue ref does. Unlike Vue, there are no proxies, `computed` or automatic dependency tracking, so values are read and written through `cx`.

## Why macros

gpui-utils uses a macro only where it checks something at compile time that plain Rust can't, or generates the types that do the checking. Each one turns a mistake that would otherwise show up at run time into a compile error:

| Macro | What it checks |
| --- | --- |
| `tw!`, `tw_class!` | Parses Tailwind class strings at compile time, so an unknown class or theme value is an error. |
| `tw_color!` | Resolves a theme color at compile time, so a misspelled color is an error. |
| `cva!` | Generates an enum per variant and a typed `Props`, so a wrong variant name or value is an error, as TypeScript's `VariantProps` makes it. |
| `tsx!` | Parses markup that isn't Rust syntax, checking tags, attributes and classes. |
| `#[derive(Props)]` | Generates a builder that tracks required props in its type, so a missing, repeated or wrongly typed prop is an error. |
| `routes!` | Generates an enum of the routes, with params as fields, and checks the route tree, so a misspelled route or param, a duplicate name, a redirect to a missing route or a redirect loop is an error. |

## Crates

| Crate | What it is |
| --- | --- |
| `gpui-utils` | The runtime crate apps depend on. It re-exports the macros. |
| `gpui-utils-macros` | The proc macros. |
| `tw-core` | The Tailwind and cva parsers behind the macros, as a plain library. |

## Design

[`PLAN.md`](PLAN.md) describes the layout, how the code is tested against each upstream project, and the decisions behind both. [`TODO.md`](TODO.md) lists what's next.

## License

[MIT](LICENSE), copyright 2026 Onclick LLC. Parts of the code and tests are translated to Rust from these projects:

- [Tailwind CSS](https://github.com/tailwindlabs/tailwindcss) copyright Tailwind Labs, Inc. (MIT): class names and behavior, and parser cases
- [class-variance-authority](https://github.com/joe-bell/cva) copyright Joe Bell (Apache-2.0): `cva!`'s config and resolution
- [clsx](https://github.com/lukeed/clsx) copyright Luke Edwards (MIT): `cx`
- [swc](https://github.com/swc-project/swc) copyright SWC contributors (Apache-2.0): JSX cases and text rules
- [TypeScript](https://github.com/microsoft/TypeScript) copyright Microsoft Corporation (Apache-2.0): JSX conformance cases
- [Deno](https://github.com/denoland/deno) copyright the Deno authors (MIT): JSX cases
- [Vue](https://github.com/vuejs/core) copyright Evan You and Vue contributors (MIT): JSX type tests
- [babel-plugin-jsx](https://github.com/vuejs/babel-plugin-jsx) copyright vuejs (MIT): JSX tests
- [TanStack Query](https://github.com/TanStack/query) copyright Tanner Linsley (MIT): the `query` API and its tests
- Modifications copyright 2026 Onclick LLC

Each project's full notice and license is in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
