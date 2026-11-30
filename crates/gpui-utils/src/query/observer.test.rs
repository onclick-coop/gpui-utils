//! Ports of TanStack Query v5.90.3 `packages/query-core/src/__tests__/queryObserver.test.tsx`.

use crate::query::test_util::*;
use gpui::TestAppContext;
use gpui_utils::query::{
    FetchStatus, InvalidateQueryFilters, QueryFunctionContext, QueryKey, QueryObserver, QueryObserverResult, QueryOptions, QueryStatus,
    RefetchType, STALE_NEVER,
};

type Key = QueryKey<&'static str, TestError>;

#[derive(Debug, Clone, PartialEq)]
struct Count {
    count: usize,
}

#[derive(Debug, Clone, PartialEq)]
struct MyCount {
    my_count: usize,
}

fn record<S, E>(results: &Calls<QueryObserverResult<S, E>>) -> impl Fn(&QueryObserverResult<S, E>) + Send + Sync + 'static
where
    S: Send + Sync + 'static,
    E: Send + Sync + 'static,
{
    let results = results.clone();
    move |result| results.push(result.clone())
}

fn refetch<S, E>(cx: &TestAppContext, observer: &QueryObserver<impl Send + Sync + 'static, E, S>) -> QueryObserverResult<S, E>
where
    S: Send + Sync + 'static,
    E: Send + Sync + 'static,
{
    let result = spawn(cx, observer.refetch());
    flush(cx);
    result.take()
}

// queryObserver.test.tsx: should trigger a fetch when subscribed
#[gpui::test]
fn should_trigger_a_fetch_when_subscribed(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (calls, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::new(key, query_fn));
    let sub = observer.subscribe(|_| {});
    drop(sub);
    flush(cx);
    assert_eq!(calls.get(), 1);
}

// queryObserver.test.tsx: should be able to read latest data after subscribing
#[gpui::test]
fn should_be_able_to_read_latest_data_after_subscribing(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    client.set_query_data(&key, "data");
    let observer = QueryObserver::new(&client, QueryOptions::key(key).enabled(false));
    let _sub = observer.subscribe(|_| {});
    let result = observer.get_current_result();
    assert_eq!(result.status, QueryStatus::Success);
    assert_eq!(result.data.as_deref(), Some(&"data"));
}

fn disabled_observer(cx: &TestAppContext, key: &Key, count: &Counter) -> QueryOptions<&'static str, TestError> {
    let (hits, ex) = (count.clone(), cx.executor());
    QueryOptions::new(key.clone(), move |_| {
        let (hits, ex) = (hits.clone(), ex.clone());
        async move {
            ex.timer(ms(10)).await;
            hits.hit();
            Ok("data")
        }
    })
    .stale_time(STALE_NEVER)
    .enabled(false)
}

// queryObserver.test.tsx: enabled is a callback that initially returns false > should not fetch on mount
#[gpui::test]
fn enabled_false_should_not_fetch_on_mount(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let count = Counter::default();
    let observer = QueryObserver::new(&client, disabled_observer(cx, &key, &count));
    let _sub = observer.subscribe(|_| {});
    flush(cx);
    assert_eq!(count.get(), 0);
    let result = observer.get_current_result();
    assert_eq!(result.status, QueryStatus::Pending);
    assert_eq!(result.fetch_status, FetchStatus::Idle);
    assert!(result.data.is_none());
}

// queryObserver.test.tsx: enabled is a callback that initially returns false > should not be re-fetched when invalidated with refetchType: all
#[gpui::test]
fn enabled_false_should_not_be_refetched_when_invalidated_with_refetchtype_all(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let count = Counter::default();
    let observer = QueryObserver::new(&client, disabled_observer(cx, &key, &count));
    let _sub = observer.subscribe(|_| {});
    drop(client.invalidate_queries(InvalidateQueryFilters::from(&key).refetch_type(RefetchType::All)));
    assert_eq!(count.get(), 0);
    let result = observer.get_current_result();
    assert_eq!(result.status, QueryStatus::Pending);
    assert_eq!(result.fetch_status, FetchStatus::Idle);
    advance(cx, 10);
    assert_eq!(count.get(), 0);
}

// queryObserver.test.tsx: enabled is a callback that initially returns false > should still trigger a fetch when refetch is called
#[gpui::test]
fn enabled_false_should_still_trigger_a_fetch_when_refetch_is_called(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let count = Counter::default();
    let observer = QueryObserver::new(&client, disabled_observer(cx, &key, &count));
    let _sub = observer.subscribe(|_| {});
    drop(observer.refetch());
    let result = observer.get_current_result();
    assert_eq!(result.status, QueryStatus::Pending);
    assert_eq!(result.fetch_status, FetchStatus::Fetching);
    advance(cx, 10);
    assert_eq!(count.get(), 1);
    let result = observer.get_current_result();
    assert_eq!(result.status, QueryStatus::Success);
    assert_eq!(result.fetch_status, FetchStatus::Idle);
    assert_eq!(result.data.as_deref(), Some(&"data"));
}

// queryObserver.test.tsx: enabled is a callback that initially returns false > should fetch if unsubscribed, then enabled returns true, and then re-subscribed
#[gpui::test]
fn enabled_false_should_fetch_if_unsubscribed_then_enabled_and_resubscribed(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let count = Counter::default();
    let options = disabled_observer(cx, &key, &count);
    let observer = QueryObserver::new(&client, options.clone());
    let sub = observer.subscribe(|_| {});
    assert_eq!(observer.get_current_result().fetch_status, FetchStatus::Idle);
    drop(sub);
    // Enabled is a bool here, so it changes through set_options.
    observer.set_options(options.enabled(true));
    let _sub = observer.subscribe(|_| {});
    let result = observer.get_current_result();
    assert_eq!(result.status, QueryStatus::Pending);
    assert_eq!(result.fetch_status, FetchStatus::Fetching);
    advance(cx, 10);
    assert_eq!(count.get(), 1);
}

// queryObserver.test.tsx: should be able to read latest data when re-subscribing (but not re-fetching)
#[gpui::test]
fn should_be_able_to_read_latest_data_when_resubscribing_but_not_refetching(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let count = Counter::default();
    let (hits, ex) = (count.clone(), cx.executor());
    let observer = QueryObserver::new(
        &client,
        QueryOptions::new(key, move |_| {
            let (hits, ex) = (hits.clone(), ex.clone());
            async move {
                ex.timer(ms(10)).await;
                hits.hit();
                Ok("data")
            }
        })
        .stale_time(STALE_NEVER),
    );
    let sub = observer.subscribe(|_| {});
    drop(sub);
    assert_eq!(count.get(), 0);
    let result = observer.get_current_result();
    assert_eq!(result.status, QueryStatus::Pending);
    assert_eq!(result.fetch_status, FetchStatus::Fetching);
    advance(cx, 10);
    assert_eq!(count.get(), 1);
    let _sub = observer.subscribe(|_| {});
    let result = observer.get_current_result();
    assert_eq!(result.status, QueryStatus::Success);
    assert_eq!(result.data.as_deref(), Some(&"data"));
}

// queryObserver.test.tsx: should notify when switching query
#[gpui::test]
fn should_notify_when_switching_query(cx: &mut TestAppContext) {
    let client = client(cx);
    let key1: QueryKey<u32, TestError> = query_key();
    let key2: QueryKey<u32, TestError> = query_key();
    let results = Calls::new();
    let (_, fn1) = counted(1);
    let observer = QueryObserver::new(&client, QueryOptions::new(key1, fn1));
    let sub = observer.subscribe(record(&results));
    advance(cx, 0);
    let (_, fn2) = counted(2);
    observer.set_options(QueryOptions::new(key2, fn2));
    advance(cx, 0);
    drop(sub);
    let results = results.all();
    assert_eq!(results.len(), 4);
    assert!(results[0].data.is_none() && results[0].status == QueryStatus::Pending);
    assert_eq!((results[1].data.as_deref(), results[1].status), (Some(&1), QueryStatus::Success));
    assert!(results[2].data.is_none() && results[2].status == QueryStatus::Pending);
    assert_eq!((results[3].data.as_deref(), results[3].status), (Some(&2), QueryStatus::Success));
}

fn count_options(key: &QueryKey<Count, TestError>) -> QueryOptions<Count, TestError> {
    let (_, query_fn) = counted(Count { count: 1 });
    QueryOptions::new(key.clone(), query_fn)
}

// queryObserver.test.tsx: should be able to fetch with a selector
#[gpui::test]
fn should_be_able_to_fetch_with_a_selector(cx: &mut TestAppContext) {
    let client = client(cx);
    let key = query_key();
    let observer = QueryObserver::new(&client, count_options(&key).select(|data| MyCount { my_count: data.count }));
    let results = Calls::new();
    let sub = observer.subscribe(record(&results));
    advance(cx, 0);
    drop(sub);
    assert_eq!(results.last().unwrap().data.as_deref(), Some(&MyCount { my_count: 1 }));
}

// queryObserver.test.tsx: should be able to fetch with a selector using the fetch method
#[gpui::test]
fn should_be_able_to_fetch_with_a_selector_using_the_fetch_method(cx: &mut TestAppContext) {
    let client = client(cx);
    let key = query_key();
    let observer = QueryObserver::new(&client, count_options(&key).select(|data| MyCount { my_count: data.count }));
    let result = refetch(cx, &observer);
    assert_eq!(result.data.as_deref(), Some(&MyCount { my_count: 1 }));
}

// queryObserver.test.tsx: should run the selector again if the data changed
#[gpui::test]
fn should_run_the_selector_again_if_the_data_changed(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<Count, TestError> = query_key();
    let count = Counter::default();
    let (in_fn, in_select) = (count.clone(), count.clone());
    let observer = QueryObserver::new(
        &client,
        QueryOptions::new(key, move |_| futures::future::ready(Ok(Count { count: in_fn.get() }))).structural_sharing().select(
            move |data| {
                in_select.hit();
                MyCount { my_count: data.count }
            },
        ),
    );
    let result1 = refetch(cx, &observer);
    let result2 = refetch(cx, &observer);
    assert_eq!(count.get(), 2);
    assert_eq!(result1.data.as_deref(), Some(&MyCount { my_count: 0 }));
    assert_eq!(result2.data.as_deref(), Some(&MyCount { my_count: 1 }));
}

// queryObserver.test.tsx: should run the selector again if the selector changed
#[gpui::test]
fn should_run_the_selector_again_if_the_selector_changed(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<Count, TestError> = query_key();
    let count = Counter::default();
    let results = Calls::new();
    let (c1, c2) = (count.clone(), count.clone());
    let base = count_options(&key).structural_sharing();
    let observer = QueryObserver::new(
        &client,
        base.clone().select(move |data| {
            c1.hit();
            MyCount { my_count: data.count }
        }),
    );
    let sub = observer.subscribe(record(&results));
    advance(cx, 0);
    observer.set_options(base.select(move |_| {
        c2.hit();
        MyCount { my_count: 99 }
    }));
    refetch(cx, &observer);
    drop(sub);
    assert_eq!(count.get(), 2);
    let results = results.all();
    assert_eq!(results.len(), 5);
    let shape = |r: &QueryObserverResult<MyCount, TestError>| (r.status, r.is_fetching, r.data.as_deref().map(|d| d.my_count));
    assert_eq!(shape(&results[0]), (QueryStatus::Pending, true, None));
    assert_eq!(shape(&results[1]), (QueryStatus::Success, false, Some(1)));
    assert_eq!(shape(&results[2]), (QueryStatus::Success, false, Some(99)));
    assert_eq!(shape(&results[3]), (QueryStatus::Success, true, Some(99)));
    assert_eq!(shape(&results[4]), (QueryStatus::Success, false, Some(99)));
}

// queryObserver.test.tsx: should not run the selector again if the data and selector did not change
#[gpui::test]
fn should_not_run_the_selector_again_if_the_data_and_selector_did_not_change(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<Count, TestError> = query_key();
    let count = Counter::default();
    let results = Calls::new();
    let hits = count.clone();
    let options = count_options(&key).structural_sharing().select(move |data| {
        hits.hit();
        MyCount { my_count: data.count }
    });
    let observer = QueryObserver::new(&client, options.clone());
    let sub = observer.subscribe(record(&results));
    advance(cx, 0);
    observer.set_options(options);
    refetch(cx, &observer);
    drop(sub);
    assert_eq!(count.get(), 1);
    let results = results.all();
    assert_eq!(results.len(), 4);
    let shape = |r: &QueryObserverResult<MyCount, TestError>| (r.status, r.is_fetching, r.data.as_deref().map(|d| d.my_count));
    assert_eq!(shape(&results[0]), (QueryStatus::Pending, true, None));
    assert_eq!(shape(&results[1]), (QueryStatus::Success, false, Some(1)));
    assert_eq!(shape(&results[2]), (QueryStatus::Success, true, Some(1)));
    assert_eq!(shape(&results[3]), (QueryStatus::Success, false, Some(1)));
}

// queryObserver.test.tsx: should not run the selector again if the data did not change
#[gpui::test]
fn should_not_run_the_selector_again_if_the_data_did_not_change(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<Count, TestError> = query_key();
    let count = Counter::default();
    let hits = count.clone();
    let observer = QueryObserver::new(
        &client,
        count_options(&key).structural_sharing().select(move |data| {
            hits.hit();
            MyCount { my_count: data.count }
        }),
    );
    let result1 = refetch(cx, &observer);
    let result2 = refetch(cx, &observer);
    assert_eq!(count.get(), 1);
    assert_eq!(result1.data.as_deref(), Some(&MyCount { my_count: 1 }));
    assert_eq!(result2.data.as_deref(), Some(&MyCount { my_count: 1 }));
}

// queryObserver.test.tsx: should not trigger a fetch when subscribed and disabled
#[gpui::test]
fn should_not_trigger_a_fetch_when_subscribed_and_disabled(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (calls, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::new(key, query_fn).enabled(false));
    let sub = observer.subscribe(|_| {});
    advance(cx, 0);
    drop(sub);
    assert_eq!(calls.get(), 0);
}

// queryObserver.test.tsx: should not trigger a fetch when not subscribed
#[gpui::test]
fn should_not_trigger_a_fetch_when_not_subscribed(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (calls, query_fn) = counted("data");
    let _observer = QueryObserver::new(&client, QueryOptions::new(key, query_fn));
    advance(cx, 0);
    assert_eq!(calls.get(), 0);
}

// queryObserver.test.tsx: should be able to watch a query without defining a query function
#[gpui::test]
fn should_be_able_to_watch_a_query_without_defining_a_query_function(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (calls, query_fn) = counted("data");
    let callback = Counter::default();
    let hits = callback.clone();
    let observer = QueryObserver::new(&client, QueryOptions::key(key.clone()).enabled(false));
    let sub = observer.subscribe(move |_| {
        hits.hit();
    });
    drop(client.fetch_query(QueryOptions::new(key, query_fn)));
    advance(cx, 0);
    drop(sub);
    assert_eq!(calls.get(), 1);
    assert_eq!(callback.get(), 2);
}

// queryObserver.test.tsx: should accept unresolved query config in update function
#[gpui::test]
fn should_accept_unresolved_query_config_in_update_function(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (calls, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::key(key.clone()).enabled(false));
    let results = Calls::new();
    let sub = observer.subscribe(record(&results));
    observer.set_options(QueryOptions::key(key.clone()).enabled(false).stale_time(ms(10)));
    drop(client.fetch_query(QueryOptions::new(key, query_fn)));
    advance(cx, 0);
    drop(sub);
    assert_eq!(calls.get(), 1);
    let results = results.all();
    assert_eq!(results.len(), 2);
    assert!(!results[0].is_stale && results[0].data.is_none());
    assert!(!results[1].is_stale && results[1].data.as_deref() == Some(&"data"));
}

// queryObserver.test.tsx: should be able to handle multiple subscribers
#[gpui::test]
fn should_be_able_to_handle_multiple_subscribers(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (calls, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::key(key.clone()).enabled(false));
    let results1 = Calls::new();
    let results2 = Calls::new();
    let sub1 = observer.subscribe(record(&results1));
    let sub2 = observer.subscribe(record(&results2));
    drop(client.fetch_query(QueryOptions::new(key, query_fn)));
    advance(cx, 0);
    drop(sub1);
    drop(sub2);
    assert_eq!(calls.get(), 1);
    for results in [results1.all(), results2.all()] {
        assert_eq!(results.len(), 2);
        assert!(results[0].data.is_none());
        assert_eq!(results[1].data.as_deref(), Some(&"data"));
    }
}

// queryObserver.test.tsx: should stop retry when unsubscribing
#[gpui::test]
fn should_stop_retry_when_unsubscribing(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let count = Counter::default();
    let hits = count.clone();
    let observer = QueryObserver::new(
        &client,
        QueryOptions::new(key, move |_| {
            hits.hit();
            async { Err(TestError::new("reject")) }
        })
        .retry(10)
        .retry_delay(ms(50)),
    );
    let sub = observer.subscribe(|_| {});
    advance(cx, 50);
    drop(sub);
    advance(cx, 50);
    assert_eq!(count.get(), 2);
}

// queryObserver.test.tsx: should clear interval when unsubscribing to a refetchInterval query
#[gpui::test]
fn should_clear_interval_when_unsubscribing_to_a_refetchinterval_query(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (count, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::new(key.clone(), query_fn).gc_time(ms(0)).refetch_interval(ms(10)));
    let sub = observer.subscribe(|_| {});
    flush(cx);
    assert_eq!(count.get(), 1);
    advance(cx, 10);
    assert_eq!(count.get(), 2);
    drop(sub);
    advance(cx, 10);
    assert!(client.get_query_cache().find(&key).is_none());
    assert_eq!(count.get(), 2);
}

// queryObserver.test.tsx: uses placeholderData as non-cache data when pending a query with no data
#[gpui::test]
fn uses_placeholderdata_as_non_cache_data_when_pending_a_query_with_no_data(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::new(key, query_fn).placeholder_data("placeholder"));
    let result = observer.get_current_result();
    assert_eq!(result.status, QueryStatus::Success);
    assert_eq!(result.data.as_deref(), Some(&"placeholder"));
    let results = Calls::new();
    let sub = observer.subscribe(record(&results));
    advance(cx, 0);
    drop(sub);
    let results = results.all();
    assert_eq!(results.len(), 2);
    assert_eq!((results[0].status, results[0].data.as_deref()), (QueryStatus::Success, Some(&"placeholder")));
    assert_eq!((results[1].status, results[1].data.as_deref()), (QueryStatus::Success, Some(&"data")));
}

// queryObserver.test.tsx: should structurally share placeholder data
#[gpui::test]
fn should_structurally_share_placeholder_data(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::new(key.clone(), query_fn).enabled(false).placeholder_data("{}"));
    let first = observer.get_current_result().data.unwrap();
    observer.set_options(QueryOptions::key(key).placeholder_data("{}").enabled(false));
    let second = observer.get_current_result().data.unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &second));
}

// queryObserver.test.tsx: getCurrentQuery should return the current query
#[gpui::test]
fn getcurrentquery_should_return_the_current_query(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::new(key.clone(), query_fn));
    assert_eq!(observer.get_current_query().query_key(), &key);
}

// queryObserver.test.tsx: should not refetch in background if refetchIntervalInBackground is false
#[gpui::test]
fn should_not_refetch_in_background_if_refetchintervalinbackground_is_false(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (calls, query_fn) = counted("data");
    client.set_focused(false);
    let observer =
        QueryObserver::new(&client, QueryOptions::new(key, query_fn).refetch_interval_in_background(false).refetch_interval(ms(10)));
    let sub = observer.subscribe(|_| {});
    advance(cx, 30);
    assert_eq!(calls.get(), 1);
    drop(sub);
    client.set_focused(true);
}

// queryObserver.test.tsx: disabled observers should not be stale
#[gpui::test]
fn disabled_observers_should_not_be_stale(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let observer = QueryObserver::new(&client, QueryOptions::key(key).enabled(false));
    assert!(!observer.get_current_result().is_stale);
}

// queryObserver.test.tsx: should allow staleTime as a function
// The stale time is fixed here; the timer that flips is_stale is what is checked.
#[gpui::test]
fn should_allow_staletime_as_a_function(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let observer = QueryObserver::new(&client, QueryOptions::new(key, delayed(&cx.executor(), 5, "data")).stale_time(ms(20)));
    let results = Calls::new();
    let seen = results.clone();
    let sub = observer.subscribe(move |r: &QueryObserverResult<&'static str, TestError>| {
        if r.data.is_some() {
            seen.push(r.clone());
        }
    });
    advance(cx, 25);
    assert!(!results.all()[0].is_stale);
    advance(cx, 1);
    assert!(results.all()[1].is_stale);
    drop(sub);
}

// queryObserver.test.tsx: shouldFetchOnWindowFocus should respect refetchOnWindowFocus option
#[gpui::test]
fn shouldfetchonwindowfocus_should_respect_refetchonwindowfocus_option(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, fn1) = counted("data");
    let observer1 = QueryObserver::new(&client, QueryOptions::new(key.clone(), fn1).refetch_on_window_focus(true));
    assert!(observer1.should_fetch_on_window_focus());
    let (_, fn2) = counted("data");
    let observer2 = QueryObserver::new(&client, QueryOptions::new(key, fn2).refetch_on_window_focus(false));
    assert!(!observer2.should_fetch_on_window_focus());
}

// queryObserver.test.tsx: should return isEnabled depending on enabled being resolved
#[gpui::test]
fn should_return_isenabled_depending_on_enabled_being_resolved(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::new(key, query_fn).enabled(false));
    assert!(!observer.get_current_result().is_enabled);
}

// queryObserver.test.tsx: should return isEnabled as true per default
#[gpui::test]
fn should_return_isenabled_as_true_per_default(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::new(key, query_fn));
    assert!(observer.get_current_result().is_enabled);
}

// queryObserver.test.tsx: StrictMode behavior > should deduplicate calls to queryFn
#[gpui::test]
fn strictmode_should_deduplicate_calls_to_queryfn(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let calls = Counter::default();
    let (hits, ex) = (calls.clone(), cx.executor());
    let observer = QueryObserver::new(
        &client,
        QueryOptions::new(key.clone(), move |_: QueryFunctionContext<&'static str, TestError>| {
            hits.hit();
            let ex = ex.clone();
            async move {
                ex.timer(ms(50)).await;
                Ok("data")
            }
        }),
    );
    let sub1 = observer.subscribe(|_| {});
    advance(cx, 5);
    drop(sub1);
    advance(cx, 5);
    let _sub2 = observer.subscribe(|_| {});
    advance(cx, 40);
    let state = client.get_query_state(&key).unwrap();
    assert_eq!(state.status, QueryStatus::Success);
    assert_eq!(state.data.as_deref(), Some(&"data"));
    assert_eq!(calls.get(), 1);
}

// queryObserver.test.tsx: StrictMode behavior > should resolve with data when signal was consumed
#[gpui::test]
fn strictmode_should_resolve_with_data_when_signal_was_consumed(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<String, TestError> = query_key();
    let calls = Counter::default();
    let (hits, ex) = (calls.clone(), cx.executor());
    let observer = QueryObserver::new(
        &client,
        QueryOptions::new(key.clone(), move |cx: QueryFunctionContext<String, TestError>| {
            hits.hit();
            let signal = cx.signal();
            let ex = ex.clone();
            async move {
                ex.timer(ms(50)).await;
                Ok(format!("data{}", signal.aborted()))
            }
        }),
    );
    let sub1 = observer.subscribe(|_| {});
    advance(cx, 5);
    drop(sub1);
    advance(cx, 5);
    let _sub2 = observer.subscribe(|_| {});
    advance(cx, 50);
    let state = client.get_query_state(&key).unwrap();
    assert_eq!(state.status, QueryStatus::Success);
    assert_eq!(state.data.as_deref().map(String::as_str), Some("datafalse"));
    assert_eq!(calls.get(), 2);
}
