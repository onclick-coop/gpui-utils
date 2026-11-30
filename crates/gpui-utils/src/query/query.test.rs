//! Ports of TanStack Query v5.90.3 `packages/query-core/src/__tests__/query.test.tsx`.

use std::time::Duration;

use crate::query::test_util::*;
use gpui::TestAppContext;
use gpui_utils::query::{
    CancelOptions, DefaultOptions, FetchStatus, QueryDefaults, QueryError, QueryFilters, QueryKey, QueryObserver, QueryOptions,
    QueryStatus, STALE_NEVER,
};

type Key = QueryKey<&'static str, TestError>;
type StringKey = QueryKey<String, TestError>;

const NO_REVERT: CancelOptions = CancelOptions { revert: false, silent: false };

// query.test.tsx: should use the longest garbage collection time it has seen
#[gpui::test]
fn should_use_the_longest_garbage_collection_time_it_has_seen(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    for gc in [100, 200, 10] {
        let (_, query_fn) = counted("data");
        drop(client.prefetch_query(QueryOptions::new(key.clone(), query_fn).gc_time(ms(gc))));
        flush(cx);
    }
    let query = client.get_query_cache().get(&key).unwrap();
    assert_eq!(query.gc_time(), Some(ms(200)));
}

fn failing_until_third(
    calls: &Counter,
) -> impl Fn(gpui_utils::query::QueryFunctionContext<String, TestError>) -> futures::future::Ready<Result<String, TestError>>
+ Send
+ Sync
+ 'static {
    let calls = calls.clone();
    move |_| {
        let n = calls.hit();
        futures::future::ready(if n == 3 { Ok(format!("data{n}")) } else { Err(TestError(format!("error{n}"))) })
    }
}

// query.test.tsx: should continue retry after focus regain and resolve all promises
#[gpui::test]
fn should_continue_retry_after_focus_regain_and_resolve_all_promises(cx: &mut TestAppContext) {
    let client = client(cx);
    client.set_focused(false);
    let key: StringKey = query_key();
    let calls = Counter::default();
    let promise = spawn(cx, client.fetch_query(QueryOptions::new(key, failing_until_third(&calls)).retry(3).retry_delay(ms(1))));
    assert!(!promise.is_settled());
    advance(cx, 50);
    assert!(!promise.is_settled());
    client.set_focused(true);
    assert!(!promise.is_settled());
    advance(cx, 50);
    assert_eq!(*promise.take().ok().unwrap(), "data3");
}

// query.test.tsx: should continue retry after reconnect and resolve all promises
#[gpui::test]
fn should_continue_retry_after_reconnect_and_resolve_all_promises(cx: &mut TestAppContext) {
    let client = client(cx);
    client.set_online(false);
    let key: StringKey = query_key();
    let calls = Counter::default();
    let promise = spawn(cx, client.fetch_query(QueryOptions::new(key, failing_until_third(&calls)).retry(3).retry_delay(ms(1))));
    assert!(!promise.is_settled());
    advance(cx, 1);
    assert!(!promise.is_settled());
    client.set_online(true);
    assert!(!promise.is_settled());
    advance(cx, 2);
    assert_eq!(*promise.take().ok().unwrap(), "data3");
}

// query.test.tsx: should throw a CancelledError when a paused query is cancelled
#[gpui::test]
fn should_throw_a_cancellederror_when_a_paused_query_is_cancelled(cx: &mut TestAppContext) {
    let client = client(cx);
    client.set_focused(false);
    let key: StringKey = query_key();
    let calls = Counter::default();
    let hits = calls.clone();
    let promise = spawn(
        cx,
        client.fetch_query(
            QueryOptions::new(key.clone(), move |_| {
                let n = hits.hit();
                async move { Err(TestError(format!("error{n}"))) }
            })
            .retry(3)
            .retry_delay(ms(1)),
        ),
    );
    let query = client.get_query_cache().get(&key).unwrap();
    advance(cx, 50);
    assert!(!promise.is_settled());
    query.cancel(NO_REVERT);
    flush(cx);
    assert!(matches!(promise.take(), Err(QueryError::Cancelled(_))));
    client.set_focused(true);
}

// query.test.tsx: should not throw a CancelledError when fetchQuery is in progress and the last observer unsubscribes when AbortSignal is consumed
#[gpui::test]
fn should_not_throw_a_cancellederror_when_fetchquery_is_in_progress_and_the_last_observer_unsubscribes(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: StringKey = query_key();
    let observer = QueryObserver::new(&client, QueryOptions::new(key.clone(), delayed(&cx.executor(), 100, "data".to_string())));
    let sub = observer.subscribe(|_| {});
    advance(cx, 100);
    assert_eq!(client.get_query_data(&key).unwrap().as_str(), "data");
    let ex = cx.executor();
    let promise = spawn(
        cx,
        client.fetch_query(QueryOptions::new(key.clone(), move |cx| {
            let signal = cx.signal();
            let ex = ex.clone();
            async move {
                ex.timer(ms(100)).await;
                Ok(format!("data2{}", signal.aborted()))
            }
        })),
    );
    advance(cx, 10);
    drop(sub);
    advance(cx, 90);
    assert_eq!(promise.take().ok().unwrap().as_str(), "data");
    assert_eq!(client.get_query_data(&key).unwrap().as_str(), "data");
}

// query.test.tsx: should continue if cancellation is not supported and signal is not consumed
#[gpui::test]
fn should_continue_if_cancellation_is_not_supported_and_signal_is_not_consumed(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    drop(client.prefetch_query(QueryOptions::new(key.clone(), delayed(&cx.executor(), 100, "data"))));
    advance(cx, 10);
    let observer = QueryObserver::new(&client, QueryOptions::key(key.clone()).enabled(false));
    let sub = observer.subscribe(|_| {});
    drop(sub);
    advance(cx, 90);
    let state = client.get_query_state(&key).unwrap();
    assert_eq!(state.data.as_deref(), Some(&"data"));
    assert_eq!(state.status, QueryStatus::Success);
    assert_eq!(state.data_update_count, 1);
}

// query.test.tsx: should not continue when last observer unsubscribed if the signal was consumed
#[gpui::test]
fn should_not_continue_when_last_observer_unsubscribed_if_the_signal_was_consumed(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let ex = cx.executor();
    drop(client.prefetch_query(QueryOptions::new(key.clone(), move |cx| {
        let signal = cx.signal();
        let ex = ex.clone();
        async move {
            ex.timer(ms(100)).await;
            Ok(if signal.aborted() { "aborted" } else { "data" })
        }
    })));
    advance(cx, 10);
    let observer = QueryObserver::new(&client, QueryOptions::key(key.clone()).enabled(false));
    let sub = observer.subscribe(|_| {});
    drop(sub);
    advance(cx, 90);
    let state = client.get_query_state(&key).unwrap();
    assert!(state.data.is_none());
    assert_eq!(state.status, QueryStatus::Pending);
    assert_eq!(state.fetch_status, FetchStatus::Idle);
}

// query.test.tsx: should provide an AbortSignal to the queryFn that provides info about the cancellation state
#[gpui::test]
fn should_provide_an_abortsignal_to_the_queryfn_that_provides_info_about_the_cancellation_state(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let signals = Calls::new();
    let seen = signals.clone();
    let ex = cx.executor();
    let promise = spawn(
        cx,
        client.fetch_query(
            QueryOptions::new(key.clone(), move |cx| {
                seen.push(cx.signal());
                let ex = ex.clone();
                async move {
                    ex.timer(ms(10)).await;
                    Err::<&'static str, _>(TestError::new(""))
                }
            })
            .retry(3)
            .retry_delay(ms(10)),
        ),
    );
    flush(cx);
    let query = client.get_query_cache().get(&key).unwrap();
    assert_eq!(signals.count(), 1);
    let signal = signals.all()[0].clone();
    assert!(!signal.aborted());
    query.cancel(NO_REVERT);
    advance(cx, 100);
    assert!(signal.aborted());
    assert!(matches!(promise.take(), Err(QueryError::Cancelled(_))));
}

// query.test.tsx: should not continue if explicitly cancelled
#[gpui::test]
fn should_not_continue_if_explicitly_cancelled(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let calls = Counter::default();
    let hits = calls.clone();
    let ex = cx.executor();
    let promise = spawn(
        cx,
        client.fetch_query(
            QueryOptions::new(key.clone(), move |_| {
                hits.hit();
                let ex = ex.clone();
                async move {
                    ex.timer(ms(10)).await;
                    Err::<&'static str, _>(TestError::new(""))
                }
            })
            .retry(3)
            .retry_delay(ms(10)),
        ),
    );
    flush(cx);
    let query = client.get_query_cache().get(&key).unwrap();
    query.cancel(NO_REVERT);
    advance(cx, 100);
    assert_eq!(calls.get(), 1);
    assert!(matches!(promise.take(), Err(QueryError::Cancelled(_))));
}

// query.test.tsx: should not error if reset while pending
#[gpui::test]
fn should_not_error_if_reset_while_pending(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let calls = Counter::default();
    let hits = calls.clone();
    let ex = cx.executor();
    let promise = spawn(
        cx,
        client.fetch_query(
            QueryOptions::new(key.clone(), move |_| {
                hits.hit();
                let ex = ex.clone();
                async move {
                    ex.timer(ms(10)).await;
                    Err::<&'static str, _>(TestError::new(""))
                }
            })
            .retry(3)
            .retry_delay(ms(10)),
        ),
    );
    flush(cx);
    let query = client.get_query_cache().get(&key).unwrap();
    assert_eq!(query.state().status, QueryStatus::Pending);
    query.reset();
    advance(cx, 100);
    let state = query.state();
    assert_eq!(calls.get(), 1);
    assert!(state.error.is_none());
    assert_eq!(state.fetch_status, FetchStatus::Idle);
    assert!(state.data.is_none());
    assert!(matches!(promise.take(), Err(QueryError::Cancelled(_))));
}

// query.test.tsx: should be able to refetch a cancelled query
#[gpui::test]
fn should_be_able_to_refetch_a_cancelled_query(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let calls = Counter::default();
    let hits = calls.clone();
    let ex = cx.executor();
    let query_fn = move |_| {
        hits.hit();
        let ex = ex.clone();
        async move {
            ex.timer(ms(50)).await;
            Ok("data")
        }
    };
    drop(client.prefetch_query(QueryOptions::new(key.clone(), query_fn)));
    let query = client.get_query_cache().get(&key).unwrap();
    advance(cx, 10);
    query.cancel(NO_REVERT);
    advance(cx, 100);
    assert_eq!(calls.get(), 1);
    assert_eq!(query.state().fetch_status, FetchStatus::Idle);
    let result = spawn(cx, query.fetch(false));
    advance(cx, 50);
    assert_eq!(*result.take().ok().unwrap(), "data");
    assert!(query.state().error.is_none());
    assert_eq!(calls.get(), 2);
}

// query.test.tsx: cancelling a resolved query should not have any effect
#[gpui::test]
fn cancelling_a_resolved_query_should_not_have_any_effect(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    drop(client.prefetch_query(QueryOptions::new(key.clone(), query_fn)));
    flush(cx);
    let query = client.get_query_cache().get(&key).unwrap();
    query.cancel(NO_REVERT);
    advance(cx, 10);
    assert_eq!(query.state().data.as_deref(), Some(&"data"));
}

// query.test.tsx: cancelling a rejected query should not have any effect
#[gpui::test]
fn cancelling_a_rejected_query_should_not_have_any_effect(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    drop(client.prefetch_query(QueryOptions::new(key.clone(), |_| async { Err(TestError::new("error")) })));
    flush(cx);
    let query = client.get_query_cache().get(&key).unwrap();
    query.cancel(NO_REVERT);
    advance(cx, 10);
    assert_eq!(query.state().error.as_deref(), Some(&TestError::new("error")));
}

// query.test.tsx: the previous query status should be kept when refetching
#[gpui::test]
fn the_previous_query_status_should_be_kept_when_refetching(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    drop(client.prefetch_query(QueryOptions::new(key.clone(), query_fn)));
    flush(cx);
    let query = client.get_query_cache().get(&key).unwrap();
    assert_eq!(query.state().status, QueryStatus::Success);
    drop(client.prefetch_query(QueryOptions::new(key.clone(), |_| async { Err(TestError::new("reject")) }).retry(false)));
    flush(cx);
    assert_eq!(query.state().status, QueryStatus::Error);
    let ex = cx.executor();
    drop(
        client.prefetch_query(
            QueryOptions::new(key.clone(), move |_| {
                let ex = ex.clone();
                async move {
                    ex.timer(ms(10)).await;
                    Err(TestError::new("reject"))
                }
            })
            .retry(false),
        ),
    );
    assert_eq!(query.state().status, QueryStatus::Error);
    advance(cx, 10);
    assert_eq!(query.state().status, QueryStatus::Error);
}

// query.test.tsx: queries with gcTime 0 should be removed immediately after unsubscribing
#[gpui::test]
fn queries_with_gctime_0_should_be_removed_immediately_after_unsubscribing(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (count, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::new(key.clone(), query_fn).gc_time(ms(0)).stale_time(STALE_NEVER));
    let sub1 = observer.subscribe(|_| {});
    drop(sub1);
    advance(cx, 0);
    assert!(client.get_query_cache().find(&key).is_none());
    let sub2 = observer.subscribe(|_| {});
    drop(sub2);
    advance(cx, 0);
    assert!(client.get_query_cache().find(&key).is_none());
    assert_eq!(count.get(), 1);
}

// query.test.tsx: should be garbage collected when unsubscribed to
#[gpui::test]
fn should_be_garbage_collected_when_unsubscribed_to(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::new(key.clone(), query_fn).gc_time(ms(0)));
    assert!(client.get_query_cache().find(&key).is_some());
    let sub = observer.subscribe(|_| {});
    assert!(client.get_query_cache().find(&key).is_some());
    drop(sub);
    advance(cx, 0);
    assert!(client.get_query_cache().find(&key).is_none());
}

// query.test.tsx: should be garbage collected later when unsubscribed and query is fetching
#[gpui::test]
fn should_be_garbage_collected_later_when_unsubscribed_and_query_is_fetching(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let observer = QueryObserver::new(&client, QueryOptions::new(key.clone(), delayed(&cx.executor(), 20, "data")).gc_time(ms(10)));
    let sub = observer.subscribe(|_| {});
    advance(cx, 20);
    assert!(client.get_query_cache().find(&key).is_some());
    drop(observer.refetch());
    drop(sub);
    assert!(client.get_query_cache().find(&key).is_some());
    advance(cx, 30);
    assert!(client.get_query_cache().find(&key).is_none());
}

// query.test.tsx: should not be garbage collected unless there are no subscribers
#[gpui::test]
fn should_not_be_garbage_collected_unless_there_are_no_subscribers(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::new(key.clone(), query_fn).gc_time(ms(0)));
    assert!(client.get_query_cache().find(&key).is_some());
    let sub = observer.subscribe(|_| {});
    advance(cx, 100);
    assert!(client.get_query_cache().find(&key).is_some());
    drop(sub);
    advance(cx, 100);
    assert!(client.get_query_cache().find(&key).is_none());
    client.set_query_data(&key, "data");
    advance(cx, 100);
    assert!(client.get_query_cache().find(&key).is_some());
}

// query.test.tsx: should return proper count of observers
#[gpui::test]
fn should_return_proper_count_of_observers(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    let options = QueryOptions::new(key.clone(), query_fn);
    let observer1 = QueryObserver::new(&client, options.clone());
    let observer2 = QueryObserver::new(&client, options.clone());
    let observer3 = QueryObserver::new(&client, options);
    let query = client.get_query_cache().get(&key).unwrap();
    assert_eq!(query.observers_count(), 0);
    let sub1 = observer1.subscribe(|_| {});
    let sub2 = observer2.subscribe(|_| {});
    let sub3 = observer3.subscribe(|_| {});
    assert_eq!(query.observers_count(), 3);
    drop(sub3);
    assert_eq!(query.observers_count(), 2);
    drop(sub2);
    assert_eq!(query.observers_count(), 1);
    drop(sub1);
    assert_eq!(query.observers_count(), 0);
}

// query.test.tsx: should refetch the observer when online method is called
#[gpui::test]
fn should_refetch_the_observer_when_online_method_is_called(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (calls, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::new(key, query_fn));
    let _sub = observer.subscribe(|_| {});
    flush(cx);
    client.set_online(false);
    client.set_online(true);
    flush(cx);
    assert_eq!(calls.get(), 2);
}

// query.test.tsx: should not change state on invalidate() if already invalidated
#[gpui::test]
fn should_not_change_state_on_invalidate_if_already_invalidated(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    drop(client.prefetch_query(QueryOptions::new(key.clone(), query_fn)));
    flush(cx);
    let query = client.get_query_cache().get(&key).unwrap();
    let updates = Counter::default();
    let seen = updates.clone();
    let observer = QueryObserver::new(&client, QueryOptions::key(key).enabled(false));
    let _sub = observer.subscribe(move |_| {
        seen.hit();
    });
    query.invalidate();
    assert!(query.state().is_invalidated);
    let before = updates.get();
    query.invalidate();
    assert_eq!(updates.get(), before);
}

// query.test.tsx: should work with initialDataUpdatedAt set to zero
#[gpui::test]
fn should_work_with_initialdataupdatedat_set_to_zero(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let zero = cx.executor().now();
    advance(cx, 1000);
    let (_, query_fn) = counted("data");
    drop(client.prefetch_query(
        QueryOptions::new(key.clone(), query_fn).stale_time(STALE_NEVER).initial_data("initial").initial_data_updated_at(zero),
    ));
    flush(cx);
    let state = client.get_query_state(&key).unwrap();
    assert_eq!(state.data.as_deref(), Some(&"initial"));
    assert_eq!(state.status, QueryStatus::Success);
    assert_eq!(state.data_updated_at, Some(zero));
}

// query.test.tsx: queries should be garbage collected even if they never fetched
#[gpui::test]
fn queries_should_be_garbage_collected_even_if_they_never_fetched(cx: &mut TestAppContext) {
    let client = client_with(
        cx,
        DefaultOptions { queries: QueryDefaults { gc_time: ms(10), ..QueryDefaults::default() }, ..DefaultOptions::default() },
    );
    let key: Key = query_key();
    client.set_query_data(&key, "data");
    advance(cx, 10);
    assert!(client.get_query_cache().find_all(QueryFilters::all()).is_empty());
}

// query.test.tsx: should always revert to idle state (#5968)
#[gpui::test]
fn should_always_revert_to_idle_state_5968(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: StringKey = query_key();
    let mocked = std::sync::Arc::new(parking_lot::Mutex::new(vec![1]));
    let ex = cx.executor();
    let data = mocked.clone();
    let query_fn = move |cx: gpui_utils::query::QueryFunctionContext<String, TestError>| {
        let signal = cx.signal();
        let ex = ex.clone();
        let data = data.clone();
        async move {
            for _ in 0..50 {
                if signal.aborted() {
                    return Err(TestError::new("aborted"));
                }
                ex.timer(ms(1)).await;
            }
            let joined: Vec<String> = data.lock().iter().map(|n| n.to_string()).collect();
            Ok(joined.join(" - "))
        }
    };
    let observer = QueryObserver::new(&client, QueryOptions::new(key.clone(), query_fn.clone()));
    let sub = observer.subscribe(|_| {});
    advance(cx, 50);
    assert_eq!(observer.get_current_result().data.unwrap().as_str(), "1");
    assert_eq!(observer.get_current_result().fetch_status, FetchStatus::Idle);
    *mocked.lock() = vec![1, 2];
    drop(client.invalidate_queries(&key));
    advance(cx, 5);
    drop(client.invalidate_queries(&key));
    advance(cx, 5);
    drop(sub);
    advance(cx, 5);
    let state = client.get_query_state(&key).unwrap();
    assert_eq!(state.status, QueryStatus::Success);
    assert_eq!(state.data.unwrap().as_str(), "1");
    assert_eq!(state.fetch_status, FetchStatus::Idle);
    let new_observer = QueryObserver::new(&client, QueryOptions::new(key, query_fn));
    let seen: Calls<Option<String>> = Calls::new();
    let spy = seen.clone();
    let _sub = new_observer.subscribe(move |result| spy.push(result.data.as_deref().cloned()));
    advance(cx, 60);
    assert!(seen.all().contains(&Some("1 - 2".to_string())));
}

// query.test.tsx: should not reject a promise when silently cancelled in the background
#[gpui::test]
fn should_not_reject_a_promise_when_silently_cancelled_in_the_background(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: StringKey = query_key();
    let x = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    client.set_query_data(&key, "initial".to_string());
    let calls = Counter::default();
    let (hits, value, ex) = (calls.clone(), x.clone(), cx.executor());
    let promise = spawn(
        cx,
        client.fetch_query(QueryOptions::new(key.clone(), move |_| {
            hits.hit();
            let (ex, value) = (ex.clone(), value.clone());
            async move {
                ex.timer(ms(100)).await;
                Ok(format!("data{}", value.load(std::sync::atomic::Ordering::SeqCst)))
            }
        })),
    );
    advance(cx, 10);
    assert_eq!(calls.get(), 1);
    x.store(1, std::sync::atomic::Ordering::SeqCst);
    drop(client.refetch_queries(&key));
    advance(cx, 10);
    advance(cx, 100);
    assert_eq!(promise.take().ok().unwrap().as_str(), "data1");
    assert_eq!(calls.get(), 2);
}

// query.test.tsx: should use queryFn from observer if not provided in options
#[gpui::test]
fn should_use_queryfn_from_observer_if_not_provided_in_options(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let (_, query_fn) = counted("data");
    let observer = QueryObserver::new(&client, QueryOptions::new(key.clone(), query_fn).enabled(false));
    let _sub = observer.subscribe(|_| {});
    client.set_query_data(&key, "seed");
    let query = client.get_query_cache().get(&key).unwrap();
    // A key-only option set leaves the query without its own function.
    query.set_options(&QueryOptions::key(key.clone()));
    let result = spawn(cx, query.fetch(false));
    flush(cx);
    assert_eq!(*result.take().ok().unwrap(), "data");
}

// query.test.tsx: should call initialData function when it is a function
#[gpui::test]
fn should_call_initialdata_function_when_it_is_a_function(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let calls = Counter::default();
    let hits = calls.clone();
    let (_, query_fn) = counted("data");
    let observer = QueryObserver::new(
        &client,
        QueryOptions::new(key.clone(), query_fn).initial_data_fn(move || {
            hits.hit();
            Some("initial data")
        }),
    );
    assert_eq!(calls.get(), 1);
    assert_eq!(observer.get_current_query().state().data.as_deref(), Some(&"initial data"));
}

// query.test.tsx: should update initialData when Query exists without data
#[gpui::test]
fn should_update_initialdata_when_query_exists_without_data(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: Key = query_key();
    let calls = Counter::default();
    let (hits, ex) = (calls.clone(), cx.executor());
    let query_fn = move |_: gpui_utils::query::QueryFunctionContext<&'static str, TestError>| {
        hits.hit();
        let ex = ex.clone();
        async move {
            ex.timer(ms(100)).await;
            Ok("data")
        }
    };
    let start = cx.executor().now();
    let promise = spawn(cx, client.prefetch_query(QueryOptions::new(key.clone(), query_fn.clone()).stale_time(ms(1000))));
    advance(cx, 50);
    let state = client.get_query_state(&key).unwrap();
    assert!(state.data.is_none());
    assert_eq!(state.status, QueryStatus::Pending);
    assert_eq!(state.fetch_status, FetchStatus::Fetching);
    let at = start + Duration::from_millis(10);
    let observer = QueryObserver::new(
        &client,
        QueryOptions::new(key.clone(), query_fn).stale_time(ms(1000)).initial_data("initialData").initial_data_updated_at(at),
    );
    let sub = observer.subscribe(|_| {});
    let state = client.get_query_state(&key).unwrap();
    assert_eq!(state.data.as_deref(), Some(&"initialData"));
    assert_eq!(state.data_updated_at, Some(at));
    assert_eq!(state.status, QueryStatus::Success);
    assert_eq!(state.fetch_status, FetchStatus::Fetching);
    advance(cx, 50);
    assert!(promise.is_settled());
    let state = client.get_query_state(&key).unwrap();
    assert_eq!(state.data.as_deref(), Some(&"data"));
    assert_eq!(state.fetch_status, FetchStatus::Idle);
    assert_eq!(calls.get(), 1);
    drop(sub);
    client.get_query_cache().get(&key).unwrap().reset();
    let state = client.get_query_state(&key).unwrap();
    assert_eq!(state.data.as_deref(), Some(&"initialData"));
    assert_eq!(state.status, QueryStatus::Success);
    assert_eq!(state.fetch_status, FetchStatus::Idle);
}
