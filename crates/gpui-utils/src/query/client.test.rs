//! Ports of TanStack Query v5.90.3 `packages/query-core/src/__tests__/queryClient.test.tsx`.

use crate::query::test_util::*;
use gpui::TestAppContext;
use gpui_utils::query::{
    CancelOptions, FetchStatus, GC_NEVER, MutationObserver, MutationOptions, QueryError, QueryFilters, QueryKey, QueryObserver,
    QueryOptions, QueryStatus, QueryTypeFilter, RefetchOptions, RefetchType, STALE_NEVER,
};
use gpui_utils::query_prefix;

type Key = QueryKey<&'static str, TestError>;

// queryClient.test.tsx: setQueryData > should not crash if query could not be found
#[gpui::test]
fn setquerydata_should_not_crash_if_query_could_not_be_found(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<String, TestError> = query_key();
    let data = client.set_query_data_with(&key, |previous| Some(format!("{}James", previous.map(|p| p.as_str()).unwrap_or(""))));
    assert_eq!(data.as_deref().map(String::as_str), Some("James"));
}

// queryClient.test.tsx: setQueryData > should create a new query if query was not found 1
#[gpui::test]
fn setquerydata_should_create_a_new_query_if_query_was_not_found_1(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    client.set_query_data(&key, "bar");
    assert_eq!(client.get_query_data(&key).as_deref(), Some(&"bar"));
}

// queryClient.test.tsx: setQueryData > should create a new query if query was not found 2
#[gpui::test]
fn setquerydata_should_create_a_new_query_if_query_was_not_found_2(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    client.set_query_data(&key, "qux");
    assert_eq!(client.get_query_data(&key).as_deref(), Some(&"qux"));
}

// queryClient.test.tsx: setQueryData > should not create a new query if query was not found and updater returns undefined
#[gpui::test]
fn setquerydata_should_not_create_a_new_query_if_updater_returns_undefined(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    assert!(client.get_query_cache().find(&key).is_none());
    client.set_query_data_with(&key, |_| None);
    assert!(client.get_query_cache().find(&key).is_none());
}

// queryClient.test.tsx: setQueryData > should not update query data if updater returns undefined
#[gpui::test]
fn setquerydata_should_not_update_query_data_if_updater_returns_undefined(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    client.set_query_data(&key, "qux");
    client.set_query_data_with(&key, |_| None);
    assert_eq!(client.get_query_data(&key).as_deref(), Some(&"qux"));
}

// queryClient.test.tsx: setQueryData > should accept an update function
#[gpui::test]
fn setquerydata_should_accept_an_update_function(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<String, TestError> = query_key();
    let calls = Counter::default();
    client.set_query_data(&key, "test data".to_string());
    let hits = calls.clone();
    client.set_query_data_with(&key, |old| {
        hits.hit();
        Some(format!("new data + {}", old.unwrap()))
    });
    assert_eq!(calls.get(), 1);
    let query = client.get_query_cache().get(&key).unwrap();
    assert_eq!(query.state().data.as_deref().unwrap(), "new data + test data");
}

// queryClient.test.tsx: setQueryData > should not set isFetching to false
#[gpui::test]
fn setquerydata_should_not_set_isfetching_to_false(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<u32, TestError> = query_key();
    drop(client.prefetch_query(QueryOptions::new(key.clone(), delayed(&cx.executor(), 10, 23))));
    let state = client.get_query_state(&key).unwrap();
    assert!(state.data.is_none());
    assert_eq!(state.fetch_status, FetchStatus::Fetching);
    client.set_query_data(&key, 42);
    let state = client.get_query_state(&key).unwrap();
    assert_eq!(state.data.as_deref(), Some(&42));
    assert_eq!(state.fetch_status, FetchStatus::Fetching);
    advance(cx, 10);
    let state = client.get_query_state(&key).unwrap();
    assert_eq!(state.data.as_deref(), Some(&23));
    assert_eq!(state.fetch_status, FetchStatus::Idle);
}

// queryClient.test.tsx: isFetching > should return length of fetching queries
#[gpui::test]
fn isfetching_should_return_length_of_fetching_queries(cx: &mut TestAppContext) {
    let client = client(cx);
    assert_eq!(client.is_fetching(QueryFilters::all()), 0);
    let first: Key = query_key();
    drop(client.prefetch_query(QueryOptions::new(first, delayed(&cx.executor(), 10, "data"))));
    assert_eq!(client.is_fetching(QueryFilters::all()), 1);
    let second: Key = query_key();
    drop(client.prefetch_query(QueryOptions::new(second, delayed(&cx.executor(), 5, "data"))));
    assert_eq!(client.is_fetching(QueryFilters::all()), 2);
    advance(cx, 5);
    assert_eq!(client.is_fetching(QueryFilters::all()), 1);
    advance(cx, 5);
    assert_eq!(client.is_fetching(QueryFilters::all()), 0);
}

// queryClient.test.tsx: isMutating > should return length of mutating
#[gpui::test]
fn ismutating_should_return_length_of_mutating(cx: &mut TestAppContext) {
    let client = client(cx);
    assert_eq!(client.is_mutating(), 0);
    let ex = cx.executor();
    let slow = MutationObserver::new(
        &client,
        MutationOptions::new(move |_: (), _| {
            let ex = ex.clone();
            async move {
                ex.timer(ms(10)).await;
                Ok::<_, TestError>("data")
            }
        }),
    );
    drop(slow.mutate(()));
    assert_eq!(client.is_mutating(), 1);
    let ex = cx.executor();
    let fast = MutationObserver::new(
        &client,
        MutationOptions::new(move |_: (), _| {
            let ex = ex.clone();
            async move {
                ex.timer(ms(5)).await;
                Ok::<_, TestError>("data")
            }
        }),
    );
    drop(fast.mutate(()));
    assert_eq!(client.is_mutating(), 2);
    advance(cx, 5);
    assert_eq!(client.is_mutating(), 1);
    advance(cx, 5);
    assert_eq!(client.is_mutating(), 0);
}

// queryClient.test.tsx: getQueryData > should return the query data if the query is found
#[gpui::test]
fn getquerydata_should_return_the_query_data_if_the_query_is_found(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = gpui_utils::query_key!["getquerydata_found", "id"];
    client.set_query_data(&key, "bar");
    assert_eq!(client.get_query_data(&key).as_deref(), Some(&"bar"));
}

// queryClient.test.tsx: getQueryData > should return undefined if the query is not found
#[gpui::test]
fn getquerydata_should_return_undefined_if_the_query_is_not_found(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    assert!(client.get_query_data(&key).is_none());
}

// queryClient.test.tsx: getQueryData > should match exact by default
#[gpui::test]
fn getquerydata_should_match_exact_by_default(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = gpui_utils::query_key!["getquerydata_exact", "id"];
    client.set_query_data(&key, "bar");
    let prefix: Key = gpui_utils::query_key!["getquerydata_exact"];
    assert!(client.get_query_data(&prefix).is_none());
}

// queryClient.test.tsx: ensureQueryData > should return the cached query data if the query is found
#[gpui::test]
fn ensurequerydata_should_return_the_cached_query_data_if_the_query_is_found(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    client.set_query_data(&key, "bar");
    let (_, query_fn) = counted("data");
    let result = spawn(cx, client.ensure_query_data(QueryOptions::new(key, query_fn)));
    flush(cx);
    assert_eq!(*result.take().ok().unwrap(), "bar");
}

// queryClient.test.tsx: ensureQueryData > should call fetchQuery and return its results if the query is not found
#[gpui::test]
fn ensurequerydata_should_call_fetchquery_and_return_its_results_if_the_query_is_not_found(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    let result = spawn(cx, client.ensure_query_data(QueryOptions::new(key, query_fn)));
    flush(cx);
    assert_eq!(*result.take().ok().unwrap(), "data");
}

// queryClient.test.tsx: ensureQueryData > should return the cached query data if the query is found and preFetchQuery in the background when revalidateIfStale is set
#[gpui::test]
fn ensurequerydata_should_return_cached_data_and_prefetch_when_revalidateifstale_is_set(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    client.set_query_data(&key, "old");
    let options = QueryOptions::new(key.clone(), delayed(&cx.executor(), 10, "new"));
    let first = spawn(cx, client.ensure_query_data_with(options.clone(), true));
    flush(cx);
    assert_eq!(*first.take().ok().unwrap(), "old");
    advance(cx, 20);
    let second = spawn(cx, client.ensure_query_data_with(options, true));
    flush(cx);
    assert_eq!(*second.take().ok().unwrap(), "new");
}

// queryClient.test.tsx: ensureQueryData > should not fetch with initialDat
#[gpui::test]
fn ensurequerydata_should_not_fetch_with_initialdat(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (calls, query_fn) = counted("data");
    let result = spawn(cx, client.ensure_query_data(QueryOptions::new(key, query_fn).initial_data("initial")));
    flush(cx);
    assert_eq!(*result.take().ok().unwrap(), "initial");
    assert_eq!(calls.get(), 0);
}

// queryClient.test.tsx: fetchQuery > should not retry by default
#[gpui::test]
fn fetchquery_should_not_retry_by_default(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let calls = Counter::default();
    let hits = calls.clone();
    let result = spawn(
        cx,
        client.fetch_query(QueryOptions::new(key, move |_| {
            hits.hit();
            async { Err(TestError::new("error")) }
        })),
    );
    advance(cx, 10_000);
    let error = result.take().err().unwrap();
    assert_eq!(**error.error().unwrap(), TestError::new("error"));
    assert_eq!(calls.get(), 1);
}

// queryClient.test.tsx: fetchQuery > should return the cached data on cache hit
#[gpui::test]
fn fetchquery_should_return_the_cached_data_on_cache_hit(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    // TanStack shares structure by default; here it is opt-in.
    let options = QueryOptions::new(key, query_fn).structural_sharing();
    let first = spawn(cx, client.fetch_query(options.clone()));
    flush(cx);
    let first = first.take().ok().unwrap();
    let second = spawn(cx, client.fetch_query(options));
    flush(cx);
    let second = second.take().ok().unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &second));
}

// queryClient.test.tsx: fetchQuery > should be able to fetch when garbage collection time is set to 0 and then be removed
#[gpui::test]
fn fetchquery_should_be_able_to_fetch_when_gc_time_is_0_and_then_be_removed(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<u32, TestError> = query_key();
    let promise = spawn(cx, client.fetch_query(QueryOptions::new(key.clone(), delayed(&cx.executor(), 10, 1)).gc_time(ms(0))));
    advance(cx, 10);
    assert_eq!(*promise.take().ok().unwrap(), 1);
    advance(cx, 1);
    assert!(client.get_query_data(&key).is_none());
}

// queryClient.test.tsx: fetchQuery > should keep a query in cache if garbage collection time is Infinity
#[gpui::test]
fn fetchquery_should_keep_a_query_in_cache_if_gc_time_is_infinity(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<u32, TestError> = query_key();
    let promise = spawn(cx, client.fetch_query(QueryOptions::new(key.clone(), delayed(&cx.executor(), 10, 1)).gc_time(GC_NEVER)));
    advance(cx, 10);
    let result2 = client.get_query_data(&key);
    assert_eq!(*promise.take().ok().unwrap(), 1);
    assert_eq!(result2.as_deref(), Some(&1));
}

// queryClient.test.tsx: fetchQuery > should not force fetch
#[gpui::test]
fn fetchquery_should_not_force_fetch(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    client.set_query_data(&key, "og");
    let (_, query_fn) = counted("new");
    let first = spawn(cx, client.fetch_query(QueryOptions::new(key, query_fn).initial_data("initial").stale_time(ms(100))));
    flush(cx);
    assert_eq!(*first.take().ok().unwrap(), "og");
}

// queryClient.test.tsx: fetchQuery > should only fetch if the data is older then the given stale time
#[gpui::test]
fn fetchquery_should_only_fetch_if_the_data_is_older_then_the_given_stale_time(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<usize, TestError> = query_key();
    let count = Counter::default();
    let hits = count.clone();
    let query_fn = move |_| {
        let n = hits.hit();
        async move { Ok(n) }
    };
    client.set_query_data(&key, 0);
    let options = QueryOptions::new(key, query_fn);
    let first = spawn(cx, client.fetch_query(options.clone().stale_time(ms(100))));
    flush(cx);
    assert_eq!(*first.take().ok().unwrap(), 0);
    advance(cx, 10);
    let second = spawn(cx, client.fetch_query(options.clone().stale_time(ms(10))));
    flush(cx);
    assert_eq!(*second.take().ok().unwrap(), 1);
    let third = spawn(cx, client.fetch_query(options.clone().stale_time(ms(10))));
    flush(cx);
    assert_eq!(*third.take().ok().unwrap(), 1);
    advance(cx, 10);
    let fourth = spawn(cx, client.fetch_query(options.stale_time(ms(10))));
    flush(cx);
    assert_eq!(*fourth.take().ok().unwrap(), 2);
}

// queryClient.test.tsx: prefetchQuery > should return undefined when an error is thrown
#[gpui::test]
fn prefetchquery_should_return_undefined_when_an_error_is_thrown(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let result = spawn(cx, client.prefetch_query(QueryOptions::new(key, |_| async { Err(TestError::new("error")) }).retry(false)));
    flush(cx);
    let () = result.take();
}

// queryClient.test.tsx: prefetchQuery > should be garbage collected after gcTime if unused
#[gpui::test]
fn prefetchquery_should_be_garbage_collected_after_gctime_if_unused(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    let done = spawn(cx, client.prefetch_query(QueryOptions::new(key.clone(), query_fn).gc_time(ms(10))));
    flush(cx);
    assert!(done.is_settled());
    assert!(client.get_query_cache().find(&key).is_some());
    advance(cx, 15);
    assert!(client.get_query_cache().find(&key).is_none());
}

// queryClient.test.tsx: removeQueries > should not crash when exact is provided
#[gpui::test]
fn removequeries_should_not_crash_when_exact_is_provided(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    drop(client.prefetch_query(QueryOptions::new(key.clone(), query_fn)));
    flush(cx);
    assert!(client.get_query_cache().find(&key).is_some());
    client.remove_queries(QueryFilters::key(&key).exact());
    assert!(client.get_query_cache().find(&key).is_none());
}

// queryClient.test.tsx: cancelQueries > should revert queries to their previous state
#[gpui::test]
fn cancelqueries_should_revert_queries_to_their_previous_state(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    client.set_query_data(&key, "data");
    let pending = spawn(cx, client.fetch_query(QueryOptions::new(key.clone(), delayed(&cx.executor(), 1000, "data2"))));
    advance(cx, 10);
    drop(client.cancel_queries(QueryFilters::all()));
    flush(cx);
    assert_eq!(*pending.take().ok().unwrap(), "data");
    let state = client.get_query_state(&key).unwrap();
    assert_eq!(state.data.as_deref(), Some(&"data"));
    assert_eq!(state.status, QueryStatus::Success);
}

// queryClient.test.tsx: cancelQueries > should not revert if revert option is set to false
#[gpui::test]
fn cancelqueries_should_not_revert_if_revert_option_is_set_to_false(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    drop(client.fetch_query(QueryOptions::new(key.clone(), query_fn)));
    flush(cx);
    drop(client.prefetch_query(QueryOptions::new(key.clone(), delayed(&cx.executor(), 1000, "data2")).stale_time(ms(0))));
    advance(cx, 10);
    drop(client.cancel_queries_with(&key, CancelOptions { revert: false, silent: false }));
    // TanStack stores the CancelledError as the query error; a typed error
    // can't hold it, so the fetch just stops without reverting.
    let state = client.get_query_state(&key).unwrap();
    assert_eq!(state.fetch_status, FetchStatus::Idle);
    assert_eq!(state.data.as_deref(), Some(&"data"));
}

// queryClient.test.tsx: cancelQueries > should throw CancelledError for imperative methods when initial fetch is cancelled
#[gpui::test]
fn cancelqueries_should_throw_cancellederror_when_initial_fetch_is_cancelled(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<u32, TestError> = query_key();
    let promise = spawn(cx, client.fetch_query(QueryOptions::new(key.clone(), delayed(&cx.executor(), 50, 25))));
    advance(cx, 10);
    drop(client.cancel_queries(&key));
    flush(cx);
    assert!(matches!(promise.take(), Err(QueryError::Cancelled(_))));
    let state = client.get_query_state(&key).unwrap();
    assert_eq!(state.status, QueryStatus::Pending);
    assert_eq!(state.fetch_status, FetchStatus::Idle);
    assert!(state.data.is_none());
    assert!(state.error.is_none());
}

fn fetched(cx: &TestAppContext, client: &gpui_utils::query::QueryClient, key: &Key, value: &'static str) -> Counter {
    let (calls, query_fn) = counted(value);
    let calls_out = calls.clone();
    drop(client.fetch_query(QueryOptions::new(key.clone(), query_fn)));
    flush(cx);
    let _ = calls;
    calls_out
}

fn counted_options(key: &Key, calls: &Counter, value: &'static str) -> QueryOptions<&'static str, TestError> {
    let hits = calls.clone();
    QueryOptions::new(key.clone(), move |_| {
        hits.hit();
        futures::future::ready(Ok(value))
    })
}

// queryClient.test.tsx: refetchQueries > should not refetch if all observers are disabled
#[gpui::test]
fn refetchqueries_should_not_refetch_if_all_observers_are_disabled(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let calls = fetched(cx, &client, &key, "data");
    let observer1 = QueryObserver::new(&client, counted_options(&key, &calls, "data").enabled(false));
    let _sub = observer1.subscribe(|_| {});
    drop(client.refetch_queries(QueryFilters::all()));
    flush(cx);
    observer1.destroy();
    assert_eq!(calls.get(), 1);
}

// queryClient.test.tsx: refetchQueries > should refetch if at least one observer is enabled
#[gpui::test]
fn refetchqueries_should_refetch_if_at_least_one_observer_is_enabled(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let calls = fetched(cx, &client, &key, "data");
    let observer1 = QueryObserver::new(&client, counted_options(&key, &calls, "data").enabled(false));
    let observer2 = QueryObserver::new(&client, counted_options(&key, &calls, "data").refetch_on_mount(false));
    let _sub1 = observer1.subscribe(|_| {});
    let _sub2 = observer2.subscribe(|_| {});
    drop(client.refetch_queries(QueryFilters::all()));
    flush(cx);
    observer1.destroy();
    observer2.destroy();
    assert_eq!(calls.get(), 2);
}

// queryClient.test.tsx: refetchQueries > should refetch all queries when no arguments are given
#[gpui::test]
fn refetchqueries_should_refetch_all_queries_when_no_arguments_are_given(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: Key = query_key();
    let key2: Key = query_key();
    let calls1 = fetched(cx, &client, &key1, "data1");
    let calls2 = fetched(cx, &client, &key2, "data2");
    let options = counted_options(&key1, &calls1, "data1").stale_time(STALE_NEVER).initial_data("initial");
    let observer1 = QueryObserver::new(&client, options.clone());
    let observer2 = QueryObserver::new(&client, options);
    let _sub1 = observer1.subscribe(|_| {});
    let _sub2 = observer2.subscribe(|_| {});
    drop(client.refetch_queries(QueryFilters::all()));
    flush(cx);
    observer1.destroy();
    observer2.destroy();
    assert_eq!(calls1.get(), 2);
    assert_eq!(calls2.get(), 2);
}

// queryClient.test.tsx: refetchQueries > should be able to refetch all fresh queries
#[gpui::test]
fn refetchqueries_should_be_able_to_refetch_all_fresh_queries(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: Key = query_key();
    let key2: Key = query_key();
    let calls1 = fetched(cx, &client, &key1, "data1");
    let calls2 = fetched(cx, &client, &key2, "data2");
    let observer = QueryObserver::new(&client, counted_options(&key1, &calls1, "data1").stale_time(STALE_NEVER));
    let sub = observer.subscribe(|_| {});
    drop(client.refetch_queries(QueryFilters::all().query_type(QueryTypeFilter::Active).stale(false)));
    flush(cx);
    drop(sub);
    assert_eq!(calls1.get(), 2);
    assert_eq!(calls2.get(), 1);
}

// queryClient.test.tsx: refetchQueries > should be able to refetch all stale queries
#[gpui::test]
fn refetchqueries_should_be_able_to_refetch_all_stale_queries(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: Key = query_key();
    let key2: Key = query_key();
    let calls1 = fetched(cx, &client, &key1, "data1");
    let calls2 = fetched(cx, &client, &key2, "data2");
    let observer = QueryObserver::new(&client, counted_options(&key1, &calls1, "data1"));
    let sub = observer.subscribe(|_| {});
    drop(client.invalidate_queries(&key1));
    drop(client.refetch_queries(QueryFilters::all().stale(true)));
    flush(cx);
    drop(sub);
    // fetchQuery, observer mount, invalidation (cancels observer mount) and refetch
    assert_eq!(calls1.get(), 4);
    assert_eq!(calls2.get(), 1);
}

// queryClient.test.tsx: refetchQueries > should be able to refetch all stale and active queries
#[gpui::test]
fn refetchqueries_should_be_able_to_refetch_all_stale_and_active_queries(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: Key = query_key();
    let key2: Key = query_key();
    let calls1 = fetched(cx, &client, &key1, "data1");
    let calls2 = fetched(cx, &client, &key2, "data2");
    drop(client.invalidate_queries(&key1));
    let observer = QueryObserver::new(&client, counted_options(&key1, &calls1, "data1"));
    let sub = observer.subscribe(|_| {});
    drop(client.refetch_queries_with(
        QueryFilters::all().query_type(QueryTypeFilter::Active).stale(true),
        RefetchOptions { cancel_refetch: false },
    ));
    flush(cx);
    drop(sub);
    assert_eq!(calls1.get(), 2);
    assert_eq!(calls2.get(), 1);
}

// queryClient.test.tsx: refetchQueries > should be able to refetch all active and inactive queries (queryClient.refetchQueries()
#[gpui::test]
fn refetchqueries_should_be_able_to_refetch_all_active_and_inactive_queries(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: Key = query_key();
    let key2: Key = query_key();
    let calls1 = fetched(cx, &client, &key1, "data1");
    let calls2 = fetched(cx, &client, &key2, "data2");
    let observer = QueryObserver::new(&client, counted_options(&key1, &calls1, "data1").stale_time(STALE_NEVER));
    let sub = observer.subscribe(|_| {});
    drop(client.refetch_queries(QueryFilters::all()));
    flush(cx);
    drop(sub);
    assert_eq!(calls1.get(), 2);
    assert_eq!(calls2.get(), 2);
}

// queryClient.test.tsx: refetchQueries > should be able to refetch all active and inactive queries (queryClient.refetchQueries({ type: "all" }))
#[gpui::test]
fn refetchqueries_should_be_able_to_refetch_all_active_and_inactive_queries_type_all(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: Key = query_key();
    let key2: Key = query_key();
    let calls1 = fetched(cx, &client, &key1, "data1");
    let calls2 = fetched(cx, &client, &key2, "data2");
    let observer = QueryObserver::new(&client, counted_options(&key1, &calls1, "data1").stale_time(STALE_NEVER));
    let sub = observer.subscribe(|_| {});
    drop(client.refetch_queries(QueryFilters::all().query_type(QueryTypeFilter::All)));
    flush(cx);
    drop(sub);
    assert_eq!(calls1.get(), 2);
    assert_eq!(calls2.get(), 2);
}

// queryClient.test.tsx: refetchQueries > should be able to refetch only active queries
#[gpui::test]
fn refetchqueries_should_be_able_to_refetch_only_active_queries(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: Key = query_key();
    let key2: Key = query_key();
    let calls1 = fetched(cx, &client, &key1, "data1");
    let calls2 = fetched(cx, &client, &key2, "data2");
    let observer = QueryObserver::new(&client, counted_options(&key1, &calls1, "data1").stale_time(STALE_NEVER));
    let sub = observer.subscribe(|_| {});
    drop(client.refetch_queries(QueryFilters::all().query_type(QueryTypeFilter::Active)));
    flush(cx);
    drop(sub);
    assert_eq!(calls1.get(), 2);
    assert_eq!(calls2.get(), 1);
}

// queryClient.test.tsx: refetchQueries > should be able to refetch only inactive queries
#[gpui::test]
fn refetchqueries_should_be_able_to_refetch_only_inactive_queries(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: Key = query_key();
    let key2: Key = query_key();
    let calls1 = fetched(cx, &client, &key1, "data1");
    let calls2 = fetched(cx, &client, &key2, "data2");
    let observer = QueryObserver::new(&client, counted_options(&key1, &calls1, "data1").stale_time(STALE_NEVER));
    let sub = observer.subscribe(|_| {});
    drop(client.refetch_queries(QueryFilters::all().query_type(QueryTypeFilter::Inactive)));
    flush(cx);
    drop(sub);
    assert_eq!(calls1.get(), 1);
    assert_eq!(calls2.get(), 2);
}

// queryClient.test.tsx: refetchQueries > should resolve Promise immediately if query is paused
#[gpui::test]
fn refetchqueries_should_resolve_promise_immediately_if_query_is_paused(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let calls = fetched(cx, &client, &key, "data1");
    client.set_online(false);
    let done = spawn(cx, client.refetch_queries(&key));
    flush(cx);
    assert!(done.is_settled());
    assert_eq!(calls.get(), 1);
    client.set_online(true);
}

// queryClient.test.tsx: refetchQueries > should refetch if query we are offline but query networkMode is always
#[gpui::test]
fn refetchqueries_should_refetch_if_offline_but_query_networkmode_is_always(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let calls = Counter::default();
    drop(client.fetch_query(counted_options(&key, &calls, "data1").network_mode(gpui_utils::query::NetworkMode::Always)));
    flush(cx);
    client.set_online(false);
    drop(client.refetch_queries(&key));
    flush(cx);
    assert_eq!(calls.get(), 2);
    client.set_online(true);
}

// queryClient.test.tsx: invalidateQueries > should refetch active queries by default
#[gpui::test]
fn invalidatequeries_should_refetch_active_queries_by_default(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: Key = query_key();
    let key2: Key = query_key();
    let calls1 = fetched(cx, &client, &key1, "data1");
    let calls2 = fetched(cx, &client, &key2, "data2");
    let observer = QueryObserver::new(&client, counted_options(&key1, &calls1, "data1").stale_time(STALE_NEVER));
    let sub = observer.subscribe(|_| {});
    drop(client.invalidate_queries(&key1));
    drop(sub);
    flush(cx);
    assert_eq!(calls1.get(), 2);
    assert_eq!(calls2.get(), 1);
}

// queryClient.test.tsx: invalidateQueries > should not refetch inactive queries by default
#[gpui::test]
fn invalidatequeries_should_not_refetch_inactive_queries_by_default(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: Key = query_key();
    let key2: Key = query_key();
    let calls1 = fetched(cx, &client, &key1, "data1");
    let calls2 = fetched(cx, &client, &key2, "data2");
    let observer = QueryObserver::new(&client, QueryOptions::key(key1.clone()).enabled(false).stale_time(STALE_NEVER));
    let sub = observer.subscribe(|_| {});
    drop(client.invalidate_queries(&key1));
    drop(sub);
    flush(cx);
    assert_eq!(calls1.get(), 1);
    assert_eq!(calls2.get(), 1);
}

// queryClient.test.tsx: invalidateQueries > should not refetch active queries when "refetch" is "none"
#[gpui::test]
fn invalidatequeries_should_not_refetch_active_queries_when_refetch_is_none(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: Key = query_key();
    let key2: Key = query_key();
    let calls1 = fetched(cx, &client, &key1, "data1");
    let calls2 = fetched(cx, &client, &key2, "data2");
    let observer = QueryObserver::new(&client, counted_options(&key1, &calls1, "data1").stale_time(STALE_NEVER));
    let sub = observer.subscribe(|_| {});
    drop(client.invalidate_queries(gpui_utils::query::InvalidateQueryFilters::from(&key1).refetch_type(RefetchType::None)));
    drop(sub);
    flush(cx);
    assert_eq!(calls1.get(), 1);
    assert_eq!(calls2.get(), 1);
}

// queryClient.test.tsx: invalidateQueries > should refetch inactive queries when "refetch" is "inactive"
#[gpui::test]
fn invalidatequeries_should_refetch_inactive_queries_when_refetch_is_inactive(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: Key = query_key();
    let key2: Key = query_key();
    let calls1 = fetched(cx, &client, &key1, "data1");
    let calls2 = fetched(cx, &client, &key2, "data2");
    let observer = QueryObserver::new(&client, counted_options(&key1, &calls1, "data1").stale_time(STALE_NEVER).refetch_on_mount(false));
    let sub = observer.subscribe(|_| {});
    drop(sub);
    drop(client.invalidate_queries(gpui_utils::query::InvalidateQueryFilters::from(&key1).refetch_type(RefetchType::Inactive)));
    flush(cx);
    assert_eq!(calls1.get(), 2);
    assert_eq!(calls2.get(), 1);
}

// queryClient.test.tsx: invalidateQueries > should refetch active and inactive queries when "refetch" is "all"
#[gpui::test]
fn invalidatequeries_should_refetch_active_and_inactive_queries_when_refetch_is_all(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: Key = query_key();
    let key2: Key = query_key();
    let calls1 = fetched(cx, &client, &key1, "data1");
    let calls2 = fetched(cx, &client, &key2, "data2");
    let observer = QueryObserver::new(&client, counted_options(&key1, &calls1, "data1").stale_time(STALE_NEVER));
    let sub = observer.subscribe(|_| {});
    drop(client.invalidate_queries(gpui_utils::query::InvalidateQueryFilters::from(QueryFilters::all()).refetch_type(RefetchType::All)));
    drop(sub);
    flush(cx);
    assert_eq!(calls1.get(), 2);
    assert_eq!(calls2.get(), 2);
}

// queryClient.test.tsx: invalidateQueries > should not refetch disabled inactive queries even if "refetchType" is "all
#[gpui::test]
fn invalidatequeries_should_not_refetch_disabled_inactive_queries_even_if_refetchtype_is_all(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let calls = Counter::default();
    let observer = QueryObserver::new(&client, counted_options(&key, &calls, "data1").stale_time(STALE_NEVER).enabled(false));
    let sub = observer.subscribe(|_| {});
    drop(sub);
    drop(client.invalidate_queries(gpui_utils::query::InvalidateQueryFilters::from(QueryFilters::all()).refetch_type(RefetchType::All)));
    flush(cx);
    assert_eq!(calls.get(), 0);
}

// queryClient.test.tsx: invalidateQueries > should cancel ongoing fetches if cancelRefetch option is set (default value)
#[gpui::test]
fn invalidatequeries_should_cancel_ongoing_fetches_if_cancelrefetch_option_is_set(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<u32, TestError> = query_key();
    let signals = Calls::new();
    let fetch_count = Counter::default();
    let ex = cx.executor();
    let (seen, hits) = (signals.clone(), fetch_count.clone());
    let observer = QueryObserver::new(
        &client,
        QueryOptions::new(key, move |cx| {
            hits.hit();
            seen.push(cx.signal());
            let ex = ex.clone();
            async move {
                ex.timer(ms(10)).await;
                Ok(5)
            }
        })
        .initial_data(1),
    );
    let _sub = observer.subscribe(|_| {});
    drop(client.refetch_queries(QueryFilters::all()));
    advance(cx, 10);
    observer.destroy();
    let aborted = signals.all().iter().filter(|s| s.aborted()).count();
    assert_eq!(aborted, 1);
    assert_eq!(fetch_count.get(), 2);
}

// queryClient.test.tsx: invalidateQueries > should not cancel ongoing fetches if cancelRefetch option is set to false
#[gpui::test]
fn invalidatequeries_should_not_cancel_ongoing_fetches_if_cancelrefetch_option_is_false(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<u32, TestError> = query_key();
    let signals = Calls::new();
    let fetch_count = Counter::default();
    let ex = cx.executor();
    let (seen, hits) = (signals.clone(), fetch_count.clone());
    let observer = QueryObserver::new(
        &client,
        QueryOptions::new(key, move |cx| {
            hits.hit();
            seen.push(cx.signal());
            let ex = ex.clone();
            async move {
                ex.timer(ms(10)).await;
                Ok(5)
            }
        })
        .initial_data(1),
    );
    let _sub = observer.subscribe(|_| {});
    drop(client.refetch_queries_with(QueryFilters::all(), RefetchOptions { cancel_refetch: false }));
    advance(cx, 10);
    observer.destroy();
    let aborted = signals.all().iter().filter(|s| s.aborted()).count();
    assert_eq!(aborted, 0);
    assert_eq!(fetch_count.get(), 1);
}

// queryClient.test.tsx: resetQueries > should reset query
#[gpui::test]
fn resetqueries_should_reset_query(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    drop(client.prefetch_query(QueryOptions::new(key.clone(), query_fn)));
    flush(cx);
    let state = client.get_query_state(&key).unwrap();
    assert_eq!(state.data.as_deref(), Some(&"data"));
    assert_eq!(state.status, QueryStatus::Success);
    drop(client.reset_queries(&key));
    let state = client.get_query_state(&key).unwrap();
    assert!(state.data.is_none());
    assert_eq!(state.status, QueryStatus::Pending);
    assert_eq!(state.fetch_status, FetchStatus::Idle);
}

// queryClient.test.tsx: resetQueries > should reset query data to initial data if set
#[gpui::test]
fn resetqueries_should_reset_query_data_to_initial_data_if_set(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    drop(client.prefetch_query(QueryOptions::new(key.clone(), query_fn).initial_data("initial")));
    flush(cx);
    assert_eq!(client.get_query_state(&key).unwrap().data.as_deref(), Some(&"data"));
    drop(client.reset_queries(&key));
    assert_eq!(client.get_query_state(&key).unwrap().data.as_deref(), Some(&"initial"));
}

// queryClient.test.tsx: resetQueries > should refetch all active queries
#[gpui::test]
fn resetqueries_should_refetch_all_active_queries(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: Key = query_key();
    let key2: Key = query_key();
    let calls1 = Counter::default();
    let calls2 = Counter::default();
    let observer1 = QueryObserver::new(&client, counted_options(&key1, &calls1, "data1").enabled(true));
    let observer2 = QueryObserver::new(&client, counted_options(&key2, &calls2, "data2").enabled(false));
    let _sub1 = observer1.subscribe(|_| {});
    let _sub2 = observer2.subscribe(|_| {});
    drop(client.reset_queries(QueryFilters::all()));
    flush(cx);
    observer2.destroy();
    observer1.destroy();
    assert_eq!(calls1.get(), 2);
    assert_eq!(calls2.get(), 0);
}

// queryClient.test.tsx: focusManager and onlineManager > should notify queryCache and mutationCache if focused
#[gpui::test]
fn focusmanager_should_notify_querycache_if_focused(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let calls = Counter::default();
    let observer = QueryObserver::new(&client, counted_options(&key, &calls, "data"));
    let _sub = observer.subscribe(|_| {});
    flush(cx);
    assert_eq!(calls.get(), 1);
    client.set_focused(false);
    client.set_focused(true);
    flush(cx);
    assert_eq!(calls.get(), 2);
}

// queryClient.test.tsx: focusManager and onlineManager > should notify queryCache and mutationCache if online
#[gpui::test]
fn onlinemanager_should_notify_querycache_if_online(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let calls = Counter::default();
    let observer = QueryObserver::new(&client, counted_options(&key, &calls, "data"));
    let _sub = observer.subscribe(|_| {});
    flush(cx);
    assert_eq!(calls.get(), 1);
    client.set_online(false);
    client.set_online(true);
    flush(cx);
    assert_eq!(calls.get(), 2);
}

// Not a TanStack test: prefix matching, as TanStack's partialMatchKey.
#[gpui::test]
fn invalidatequeries_should_match_keys_by_prefix(cx: &mut TestAppContext) {
    let client = client(cx);
    let a: Key = gpui_utils::query_key!["prefix_todos", 1u64];
    let b: Key = gpui_utils::query_key!["prefix_todos", 2u64];
    let other: Key = gpui_utils::query_key!["prefix_users", 1u64];
    for key in [&a, &b, &other] {
        client.set_query_data(key, "x");
    }
    drop(client.invalidate_queries(query_prefix!["prefix_todos"]));
    assert!(client.get_query_cache().get(&a).unwrap().state().is_invalidated);
    assert!(client.get_query_cache().get(&b).unwrap().state().is_invalidated);
    assert!(!client.get_query_cache().get(&other).unwrap().state().is_invalidated);
}
