//! Ports of TanStack Query v5.90.3 `packages/query-core/src/__tests__/mutations.test.tsx`.

use crate::query::test_util::*;
use gpui::TestAppContext;
use gpui_utils::query::{MutationError, MutationObserver, MutationObserverResult, MutationOptions, MutationStatus};

type Result4 = MutationObserverResult<String, String, TestError, String>;

fn record(states: &Calls<Result4>) -> impl Fn(&Result4) + Send + Sync + 'static {
    let states = states.clone();
    move |state| states.push(state.clone())
}

// mutations.test.tsx: mutate should accept null values
#[gpui::test]
fn mutate_should_accept_null_values(cx: &mut TestAppContext) {
    let client = client(cx);
    let seen: Calls<Option<u32>> = Calls::new();
    let vars = seen.clone();
    let mutation = MutationObserver::new(
        &client,
        MutationOptions::new(move |v: Option<u32>, _| {
            vars.push(v);
            async move { Ok::<_, TestError>(v) }
        }),
    );
    drop(mutation.mutate(None));
    advance(cx, 0);
    assert_eq!(seen.all(), vec![None]);
}

fn assert_state(state: &Result4, status: MutationStatus, context: Option<&str>, data: Option<&str>, failure_count: u32, has_error: bool) {
    assert_eq!(state.status, status);
    assert_eq!(state.context.as_deref().map(String::as_str), context);
    assert_eq!(state.data.as_deref().map(String::as_str), data);
    assert_eq!(state.failure_count, failure_count);
    assert_eq!(state.error.is_some(), has_error);
    assert_eq!(state.is_idle, status == MutationStatus::Idle);
    assert_eq!(state.is_pending, status == MutationStatus::Pending);
    assert_eq!(state.is_success, status == MutationStatus::Success);
    assert_eq!(state.is_error, status == MutationStatus::Error);
    assert!(!state.is_paused);
}

// mutations.test.tsx: mutation should set correct success states
#[gpui::test]
fn mutation_should_set_correct_success_states(cx: &mut TestAppContext) {
    let client = client(cx);
    let ex = cx.executor();
    let mutation = MutationObserver::new(
        &client,
        MutationOptions::new(move |text: String, _| {
            let ex = ex.clone();
            async move {
                ex.timer(ms(10)).await;
                Ok::<_, TestError>(text)
            }
        })
        .on_mutate(|text, _| text.clone()),
    );
    let initial = mutation.get_current_result();
    assert_state(&initial, MutationStatus::Idle, None, None, 0, false);
    assert!(initial.variables.is_none() && initial.submitted_at.is_none());
    let states = Calls::new();
    let _sub = mutation.subscribe(record(&states));
    drop(mutation.mutate("todo".to_string()));
    advance(cx, 0);
    let all = states.all();
    assert_state(&all[0], MutationStatus::Pending, None, None, 0, false);
    assert_eq!(all[0].variables.as_deref().map(String::as_str), Some("todo"));
    assert!(all[0].submitted_at.is_some());
    advance(cx, 0);
    assert_state(&states.all()[1], MutationStatus::Pending, Some("todo"), None, 0, false);
    advance(cx, 10);
    let state = states.all()[2].clone();
    assert_state(&state, MutationStatus::Success, Some("todo"), Some("todo"), 0, false);
    assert_eq!(state.variables.as_deref().map(String::as_str), Some("todo"));
}

// mutations.test.tsx: mutation should set correct error states
#[gpui::test]
fn mutation_should_set_correct_error_states(cx: &mut TestAppContext) {
    let client = client(cx);
    let ex = cx.executor();
    let mutation = MutationObserver::new(
        &client,
        MutationOptions::new(move |_: String, _| {
            let ex = ex.clone();
            async move {
                ex.timer(ms(20)).await;
                Err::<String, _>(TestError::new("err"))
            }
        })
        .on_mutate(|text, _| text.clone())
        .retry(1)
        .retry_delay(ms(10)),
    );
    let states = Calls::new();
    let _sub = mutation.subscribe(record(&states));
    drop(mutation.mutate("todo".to_string()));
    advance(cx, 0);
    assert_state(&states.all()[0], MutationStatus::Pending, None, None, 0, false);
    advance(cx, 0);
    assert_state(&states.all()[1], MutationStatus::Pending, Some("todo"), None, 0, false);
    advance(cx, 20);
    let state = states.all()[2].clone();
    assert_state(&state, MutationStatus::Pending, Some("todo"), None, 1, false);
    assert_eq!(state.failure_reason.as_deref(), Some(&TestError::new("err")));
    advance(cx, 30);
    let state = states.all()[3].clone();
    assert_state(&state, MutationStatus::Error, Some("todo"), None, 2, true);
    assert_eq!(state.error.as_deref(), Some(&TestError::new("err")));
    assert_eq!(state.failure_reason.as_deref(), Some(&TestError::new("err")));
}

// mutations.test.tsx: mutate should throw an error if no mutationFn found
#[gpui::test]
fn mutate_should_throw_an_error_if_no_mutationfn_found(cx: &mut TestAppContext) {
    let client = client(cx);
    let mutation = MutationObserver::new(&client, MutationOptions::<(), String, TestError>::empty().retry(false));
    let result = spawn(cx, mutation.mutate(()));
    flush(cx);
    assert!(matches!(result.take(), Err(MutationError::MissingMutationFn)));
}

// mutations.test.tsx: mutate update the mutation state even without an active subscription 1
#[gpui::test]
fn mutate_update_the_mutation_state_even_without_an_active_subscription_1(cx: &mut TestAppContext) {
    let client = client(cx);
    let mutation = MutationObserver::new(&client, MutationOptions::new(|_: (), _| async { Ok::<_, TestError>("update") }));
    drop(mutation.mutate(()));
    advance(cx, 0);
    assert_eq!(mutation.get_current_result().data.as_deref(), Some(&"update"));
}

// mutations.test.tsx: mutate update the mutation state even without an active subscription 2
#[gpui::test]
fn mutate_update_the_mutation_state_even_without_an_active_subscription_2(cx: &mut TestAppContext) {
    let client = client(cx);
    let mutation = MutationObserver::new(&client, MutationOptions::new(|_: (), _| async { Ok::<_, TestError>("update") }));
    let result = spawn(cx, mutation.mutate(()));
    advance(cx, 0);
    assert_eq!(*result.take().ok().unwrap(), "update");
    assert_eq!(mutation.get_current_result().data.as_deref(), Some(&"update"));
}

// mutations.test.tsx: mutation callbacks should see updated options
#[gpui::test]
fn mutation_callbacks_should_see_updated_options(cx: &mut TestAppContext) {
    let client = client(cx);
    let on_success: Calls<u32> = Calls::new();
    let options = |n: u32, ex: gpui::BackgroundExecutor, calls: Calls<u32>| {
        MutationOptions::new(move |_: (), _| {
            let ex = ex.clone();
            async move {
                ex.timer(ms(100)).await;
                Ok::<_, TestError>("update")
            }
        })
        .on_success(move |_, _, _, _| calls.push(n))
    };
    let mutation = MutationObserver::new(&client, options(1, cx.executor(), on_success.clone()));
    drop(mutation.mutate(()));
    mutation.set_options(options(2, cx.executor(), on_success.clone()));
    advance(cx, 100);
    assert_eq!(on_success.all(), vec![2]);
}

// mutations.test.tsx: callback return types > should handle all sync callback patterns
#[gpui::test]
fn callback_return_types_should_handle_all_sync_callback_patterns(cx: &mut TestAppContext) {
    let client = client(cx);
    let results: Calls<&'static str> = Calls::new();
    let (r1, r2, r3, r4) = (results.clone(), results.clone(), results.clone(), results.clone());
    let mutation = MutationObserver::new(
        &client,
        MutationOptions::new(|_: &'static str, _| async { Ok::<_, TestError>("success") })
            .mutation_key(gpui_utils::query_prefix!["callbacks"])
            .on_mutate(move |_, _| {
                r1.push("onMutate-sync");
                "backup"
            })
            .on_success(move |_, _, _, _| r2.push("onSuccess-implicit-void"))
            .on_error(move |_, _, _, _| r3.push("onError-explicit-void"))
            .on_settled(move |_, _, _, _, _| r4.push("onSettled-return-value")),
    );
    drop(mutation.mutate("vars"));
    advance(cx, 0);
    assert_eq!(results.all(), vec!["onMutate-sync", "onSuccess-implicit-void", "onSettled-return-value"]);
}

// mutations.test.tsx: callback return types > should handle error cases with all callback patterns
#[gpui::test]
fn callback_return_types_should_handle_error_cases_with_all_callback_patterns(cx: &mut TestAppContext) {
    let client = client(cx);
    let results: Calls<String> = Calls::new();
    let (r1, r2, r3, r4) = (results.clone(), results.clone(), results.clone(), results.clone());
    let mutation = MutationObserver::new(
        &client,
        MutationOptions::new(|_: &'static str, _| async { Err::<&'static str, _>(TestError::new("mutation-error")) })
            .on_mutate(move |_, _| {
                r1.push("onMutate".into());
                "error-data"
            })
            .on_success(move |_, _, _, _| r2.push("onSuccess-should-not-run".into()))
            .on_error(move |_, _, _, _| r3.push("onError".into()))
            .on_settled(move |_, _, _, context, _| r4.push(format!("settled-error-{}", context.unwrap()))),
    );
    let result = spawn(cx, mutation.mutate("vars"));
    advance(cx, 30);
    assert_eq!(results.all(), vec!["onMutate", "onError", "settled-error-error-data"]);
    let error = result.take().err().unwrap();
    assert_eq!(**error.error().unwrap(), TestError::new("mutation-error"));
}
