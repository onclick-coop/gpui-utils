# query

TanStack Query v5 for GPUI, following `@tanstack/query-core` and `@tanstack/vue-query` (v5.90.3) with snake_case names.
It runs on `swr-core`'s `Runtime` and swr-gpui-pre's `GpuiRuntime`, so fetches, retries, staleness, and gc all use GPUI's executor clock, and `advance_clock` drives them in tests.
Views re-render through swr-gpui-pre's `Query` entity bridge.

## Example

```rust
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use gpui_utils::query::{
    MutationOptions, QueryClient, QueryKey, QueryOptions, UseMutation, UseQuery, use_mutation,
    use_query,
};
use gpui_utils::{query_key, query_prefix};

#[derive(Clone)]
struct Todo { title: String }

#[derive(Debug)]
struct ApiError(String);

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
                .stale_time(std::time::Duration::from_secs(30))
                .select(|todos| todos.len()),
            cx,
        );
        let add = use_mutation(
            client,
            MutationOptions::new(|title: String, _cx| async move { post_todo(title).await })
                .on_success(|_todo, _title, _context, cx| {
                    drop(cx.client.invalidate_queries(query_prefix!["todos"]));
                }),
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

Create the client with `QueryClient::for_app(cx)`, and share it with `provide_query_client` and `use_query_client`.
`focus_manager(&client, window, cx)` feeds window activation into `refetch_on_window_focus`.

## API

- Keys: `QueryKey<T, E>` is a key tagged with its data and error types, built with `query_key![...]`. `Key` is the untyped form for filters, built with `query_prefix![...]`; a shorter key matches every key it prefixes.
- `QueryClient`: `get_query_data`, `get_query_state`, `set_query_data`, `set_query_data_with`, `fetch_query`, `prefetch_query`, `ensure_query_data`, `invalidate_queries`, `refetch_queries`, `cancel_queries`, `remove_queries`, `reset_queries`, `is_fetching`, `is_mutating`, `set_focused`, `set_online`, `clear`.
- `QueryOptions`: `query_fn`, `enabled`, `stale_time`, `gc_time`, `retry`, `retry_delay`, `retry_on_mount`, `select`, `placeholder_data`, `initial_data`, `initial_data_updated_at`, `refetch_on_mount`, `refetch_on_window_focus`, `refetch_on_reconnect`, `refetch_interval`, `refetch_interval_in_background`, `network_mode`, `structural_sharing`.
- `QueryObserver` and `QueryObserverResult`: `status`, `fetch_status`, `data`, `error`, `is_pending`, `is_fetching`, `is_stale`, `data_updated_at`, and the rest of TanStack's flags; `refetch()`, `subscribe()`, `set_options()`.
- `MutationObserver` and `MutationOptions`: `mutation_fn`, `on_mutate`, `on_success`, `on_error`, `on_settled`, `retry`, `retry_delay`, `gc_time`.
- GPUI: `use_query`, `use_mutation`, `UseQuery::read`, `UseQuery::refetch`, `UseMutation::mutate`, `UseMutation::mutate_async`.

## Tests

`cargo test -p gpui-utils --features query` runs ports of `queryClient.test.tsx` (`src/query/client.test.rs`), `query.test.tsx` (`src/query/query.test.rs`), `queryObserver.test.tsx` (`src/query/observer.test.rs`), and `mutations.test.tsx` (`src/query/mutation.test.rs`).
Each test names its source file and original test in a comment. `src/query/gpui.test.rs` checks the GPUI bindings.

## Differences from TanStack Query

- **Keys hold only strings, integers, bools, and bytes.** They reuse swr-core's `Segment`, so there are no object segments and no partial matching inside objects; prefix matching covers whole segments.
- **A key's identity includes its data and error types.** The same segments with different types are separate queries, so a typed read never sees another type's data. Filters still match across types.
- **Structural sharing is opt-in.** `replaceEqualDeep` needs equality, which Rust only has with `T: PartialEq`, so `structural_sharing()` turns it on per query. `select` results are not shared, so "should structurally share the selector" isn't ported.
- **`enabled` and `stale_time` are values, not functions.** Change them with `set_options`. The `enabled` callback tests are ported with `set_options`; the ones that depend on a callback changing without `set_options` are not. `stale_time: 'static'` is not supported, so the static tests are not ported; `STALE_NEVER` stands in for `Infinity`.
- **A missing query function is an error from the fetch, not query state.** `QueryError::MissingQueryFn` is returned and the state is unchanged, because the typed `E` can't hold TanStack's `Error`. The same goes for `MutationError::MissingMutationFn`, and for a query function returning `undefined`, which can't happen in Rust.
- **Cancelling without revert leaves no error.** TanStack stores a `CancelledError` as the query's error; here the fetch stops and `fetch_status` returns to idle with the rest of the state kept. Waiters get `QueryError::Cancelled`.
- **Notifications are synchronous.** TanStack's `notifyManager` batches on a timer; listeners here run as each change happens, outside any lock.
- **Query functions start when the executor runs their task**, not inside the call that starts the fetch, so tests flush the executor before counting calls.
- **Callbacks are synchronous.** `on_mutate`, `on_success`, `on_error`, and `on_settled` return values, not futures; the client methods they usually call (`invalidate_queries`, `cancel_queries`, `set_query_data`) act at once and return a future only for waiting.
- **`select` can't fail**, so the selector-error tests are not ported.
- **No query meta, persister, hydration, infinite queries, `setQueryDefaults`, `setMutationDefaults`, mutation scopes, per-call mutate callbacks, cache event subscriptions, `throwOnError`, or `notifyOnChangeProps`.** Tests for those are not ported.
- **Focus and online state live on the client** (`set_focused`, `set_online`), not in global managers; `focus_manager` wires GPUI window activation to it.
- **No server mode.** There is no `isServer`, so the server retry test is not ported.
- **The GPUI bridge carries observer results, not swr's own data.** swr-gpui-pre's `Query` binds a swr `QueryHandle`, whose state has no TanStack fields, so each `use_query` and `use_mutation` publishes its observer results into the client's `SwrClient` with `set` and reads them through `swr_gpui_pre::Query`. swr's fetching, dedup, and gc are not used for queries; the TanStack state machine here owns them.
