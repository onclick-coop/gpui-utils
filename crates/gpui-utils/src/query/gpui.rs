//! GPUI bindings, the counterpart of `@tanstack/vue-query`'s composables.
//!
//! Each binding publishes its observer's results into the client's swr cache
//! and reads them back through swr-gpui-pre's [`Query`](swr_gpui_pre::Query)
//! entity, so the owning view re-renders on every change.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use gpui::{App, Context, Subscription, Window};
use swr_core::{QueryOptions as SwrOptions, SwrClient};
use swr_gpui_pre::{GpuiRuntime, Query as SwrQuery};

use super::client::QueryClient;
use super::mutation::{MutationError, MutationObserver, MutationObserverResult, MutationOptions};
use super::observer::{QueryObserver, QueryObserverResult, QuerySubscription};
use super::options::QueryOptions;
use super::types::{BoxFuture, DefaultOptions};

const RESULT_KEY: &str = "gpui-utils/query/observer";

impl QueryClient {
    /// A client on the app's background executor.
    pub fn for_app(cx: &App) -> Self {
        Self::new(Arc::new(GpuiRuntime::new(cx)))
    }

    /// [`for_app`](Self::for_app) with its own defaults.
    pub fn for_app_with_defaults(cx: &App, defaults: DefaultOptions) -> Self {
        Self::with_defaults(Arc::new(GpuiRuntime::new(cx)), defaults)
    }
}

/// Make `client` the app's client, like vue-query's `VueQueryPlugin`.
pub fn provide_query_client(client: QueryClient, cx: &mut App) {
    cx.set_global(client);
}

/// The app's client, like vue-query's `useQueryClient`. Panics if none was provided.
pub fn use_query_client(cx: &App) -> QueryClient {
    cx.global::<QueryClient>().clone()
}

fn swr_options() -> SwrOptions {
    SwrOptions { gc_time: Duration::ZERO, ..SwrOptions::immutable() }
}

/// Carry results from a listener to a GPUI entity through swr.
fn bridge<R, V>(swr: &SwrClient, id: u64, initial: R, cx: &mut Context<V>) -> (SwrQuery<R, Infallible>, Subscription)
where
    R: Send + Sync + 'static,
    V: 'static,
{
    swr.set::<_, R, Infallible>((RESULT_KEY, id), initial);
    let handle = swr.observe::<_, R, Infallible>((RESULT_KEY, id), swr_options());
    let query = SwrQuery::new(swr, handle, cx);
    let notify = cx.observe(query.state(), |_, _, cx| cx.notify());
    (query, notify)
}

/// A query bound to a GPUI view, from [`use_query`].
pub struct UseQuery<T, E, S = T>
where
    S: Send + Sync + 'static,
    E: Send + Sync + 'static,
{
    observer: QueryObserver<T, E, S>,
    state: SwrQuery<QueryObserverResult<S, E>, Infallible>,
    _subscription: QuerySubscription,
    _notify: Subscription,
}

/// Watch a query from a view, TanStack's `useQuery`. The view re-renders when
/// the result changes, and the query unsubscribes when the binding drops.
pub fn use_query<T, E, S, V>(client: &QueryClient, options: QueryOptions<T, E, S>, cx: &mut Context<V>) -> UseQuery<T, E, S>
where
    T: Send + Sync + 'static,
    E: Send + Sync + 'static,
    S: Send + Sync + 'static,
    V: 'static,
{
    let observer = QueryObserver::new(client, options);
    let id = client.shared.next_id();
    let swr = client.swr().clone();
    let (state, notify) = bridge(&swr, id, observer.get_current_result(), cx);
    let subscription = observer.subscribe(move |result| {
        swr.set::<_, QueryObserverResult<S, E>, Infallible>((RESULT_KEY, id), result.clone());
    });
    UseQuery { observer, state, _subscription: subscription, _notify: notify }
}

impl<T, E, S> UseQuery<T, E, S>
where
    T: Send + Sync + 'static,
    E: Send + Sync + 'static,
    S: Send + Sync + 'static,
{
    /// The latest result, as GPUI last saw it.
    pub fn read(&self, cx: &App) -> QueryObserverResult<S, E> {
        match &self.state.read(cx).data {
            Some(result) => (**result).clone(),
            None => self.observer.get_current_result(),
        }
    }

    /// Refetch and resolve with the new result.
    pub fn refetch(&self) -> BoxFuture<QueryObserverResult<S, E>> {
        self.observer.refetch()
    }

    /// Replace the options, for example to change the key.
    pub fn set_options(&self, options: QueryOptions<T, E, S>) {
        self.observer.set_options(options);
    }

    /// The underlying observer.
    pub fn observer(&self) -> &QueryObserver<T, E, S> {
        &self.observer
    }
}

/// A mutation bound to a GPUI view, from [`use_mutation`].
pub struct UseMutation<Va, D, E, C = ()>
where
    Va: Send + Sync + 'static,
    D: Send + Sync + 'static,
    E: Send + Sync + 'static,
    C: Send + Sync + 'static,
{
    observer: MutationObserver<Va, D, E, C>,
    state: SwrQuery<MutationObserverResult<Va, D, E, C>, Infallible>,
    _subscription: QuerySubscription,
    _notify: Subscription,
}

/// Run mutations from a view, TanStack's `useMutation`. The view re-renders
/// when the result changes.
pub fn use_mutation<Va, D, E, C, V>(
    client: &QueryClient,
    options: MutationOptions<Va, D, E, C>,
    cx: &mut Context<V>,
) -> UseMutation<Va, D, E, C>
where
    Va: Clone + Send + Sync + 'static,
    D: Send + Sync + 'static,
    E: Send + Sync + 'static,
    C: Send + Sync + 'static,
    V: 'static,
{
    let observer = MutationObserver::new(client, options);
    let id = client.shared.next_id();
    let swr = client.swr().clone();
    let (state, notify) = bridge(&swr, id, observer.get_current_result(), cx);
    let subscription = observer.subscribe(move |result| {
        swr.set::<_, MutationObserverResult<Va, D, E, C>, Infallible>((RESULT_KEY, id), result.clone());
    });
    UseMutation { observer, state, _subscription: subscription, _notify: notify }
}

impl<Va, D, E, C> UseMutation<Va, D, E, C>
where
    Va: Clone + Send + Sync + 'static,
    D: Send + Sync + 'static,
    E: Send + Sync + 'static,
    C: Send + Sync + 'static,
{
    /// The latest result, as GPUI last saw it.
    pub fn read(&self, cx: &App) -> MutationObserverResult<Va, D, E, C> {
        match &self.state.read(cx).data {
            Some(result) => (**result).clone(),
            None => self.observer.get_current_result(),
        }
    }

    /// Start a run and ignore its result, like vue-query's `mutate`.
    pub fn mutate(&self, variables: Va) {
        drop(self.observer.mutate(variables));
    }

    /// Start a run and resolve with its result, like `mutateAsync`.
    pub fn mutate_async(&self, variables: Va) -> BoxFuture<Result<Arc<D>, MutationError<E>>> {
        self.observer.mutate(variables)
    }

    /// Report idle again.
    pub fn reset(&self) {
        self.observer.reset();
    }

    /// The underlying observer.
    pub fn observer(&self) -> &MutationObserver<Va, D, E, C> {
        &self.observer
    }
}

/// Tell `client` when `window` gains or loses focus, so queries refetch on
/// focus. Keep the subscription alive with the view.
pub fn focus_manager<V: 'static>(client: &QueryClient, window: &mut Window, cx: &mut Context<V>) -> Subscription {
    let client = client.clone();
    client.set_focused(window.is_window_active());
    cx.observe_window_activation(window, move |_, window, _| {
        client.set_focused(window.is_window_active());
    })
}

#[cfg(test)]
#[path = "gpui.test.rs"]
mod tests;
