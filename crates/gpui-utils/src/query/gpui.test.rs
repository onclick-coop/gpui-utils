//! GPUI bindings: a view holding `use_query` or `use_mutation` is notified on
//! every result change. Not ports; TanStack's vue-query tests drive Vue.

use crate::query::test_util::*;
use gpui::{AppContext as _, Context, Entity, TestAppContext};
use gpui_utils::query::{
    MutationOptions, QueryClient, QueryKey, QueryOptions, QueryStatus, UseMutation, UseQuery, use_mutation, use_query,
};

struct TodoView {
    todos: UseQuery<Vec<&'static str>, TestError, usize>,
    add: UseMutation<&'static str, &'static str, TestError>,
}

impl TodoView {
    fn new(client: &QueryClient, key: QueryKey<Vec<&'static str>, TestError>, cx: &mut Context<Self>) -> Self {
        let executor = cx.background_executor().clone();
        let todos = use_query(
            client,
            QueryOptions::new(key.clone(), move |_| {
                let executor = executor.clone();
                async move {
                    executor.timer(ms(10)).await;
                    Ok(vec!["a", "b"])
                }
            })
            .select(|todos| todos.len()),
            cx,
        );
        let add = use_mutation(
            client,
            MutationOptions::new(|todo: &'static str, _| async move { Ok::<_, TestError>(todo) }).on_success(move |todo, _, _, cx| {
                let todo = *todo;
                cx.client.set_query_data_with(&key, |old| {
                    let mut todos = old.map(|t| (**t).clone()).unwrap_or_default();
                    todos.push(todo);
                    Some(todos)
                });
            }),
            cx,
        );
        Self { todos, add }
    }
}

fn count_notifies(cx: &mut TestAppContext, view: &Entity<TodoView>) -> Counter {
    let count = Counter::default();
    let hits = count.clone();
    cx.update(|cx| {
        cx.observe(view, move |_, _| {
            hits.hit();
        })
        .detach();
    });
    count
}

#[gpui::test]
fn use_query_notifies_the_view_on_every_change(cx: &mut TestAppContext) {
    let client = client(cx);
    let key = query_key();
    let view = cx.new(|cx| TodoView::new(&client, key, cx));
    let notifies = count_notifies(cx, &view);
    flush(cx);
    view.read_with(cx, |view, cx| {
        let result = view.todos.read(cx);
        assert_eq!(result.status, QueryStatus::Pending);
        assert!(result.is_fetching);
    });
    advance(cx, 10);
    view.read_with(cx, |view, cx| {
        let result = view.todos.read(cx);
        assert_eq!(result.status, QueryStatus::Success);
        assert_eq!(result.data.as_deref(), Some(&2));
    });
    assert!(notifies.get() >= 1);
}

#[gpui::test]
fn use_mutation_updates_the_query_through_on_success(cx: &mut TestAppContext) {
    let client = client(cx);
    let key = query_key();
    let view = cx.new(|cx| TodoView::new(&client, key, cx));
    advance(cx, 10);
    view.update(cx, |view, _| view.add.mutate("c"));
    advance(cx, 0);
    view.read_with(cx, |view, cx| {
        assert!(view.add.read(cx).is_success);
        assert_eq!(view.todos.read(cx).data.as_deref(), Some(&3));
    });
}

#[gpui::test]
fn dropping_the_view_unsubscribes(cx: &mut TestAppContext) {
    let client = client(cx);
    let key: QueryKey<Vec<&'static str>, TestError> = query_key();
    let view = cx.new(|cx| TodoView::new(&client, key.clone(), cx));
    advance(cx, 10);
    let query = client.get_query_cache().get(&key).unwrap();
    assert_eq!(query.observers_count(), 1);
    drop(view);
    cx.update(|_| {});
    flush(cx);
    assert_eq!(query.observers_count(), 0);
}
