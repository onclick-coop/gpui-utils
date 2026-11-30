//! [`QueryObserver`], TanStack's `QueryObserver`.

use std::fmt;
use std::sync::{Arc, Weak};
use std::time::Duration;

use futures::FutureExt as _;
use parking_lot::Mutex;
use swr_core::Instant;

use super::client::QueryClient;
use super::options::{QueryOptions, SelectFn};
use super::query::{ObserverLink, Query, is_stale_by_time};
use super::types::{BoxFuture, FetchStatus, PlaceholderData, QueryFn, QueryState, QueryStatus, RefetchOn, add_duration};

/// What an observer reports, TanStack's `QueryObserverResult`.
pub struct QueryObserverResult<S, E> {
    /// The data, after `select`, or the placeholder.
    pub data: Option<Arc<S>>,
    /// When the data was last set.
    pub data_updated_at: Option<Instant>,
    /// The last error.
    pub error: Option<Arc<E>>,
    /// When the error was last set.
    pub error_updated_at: Option<Instant>,
    /// How many times an error was set.
    pub error_update_count: u32,
    /// Failures in the current fetch.
    pub failure_count: u32,
    /// The last failure in the current fetch.
    pub failure_reason: Option<Arc<E>>,
    /// Pending, error, or success.
    pub status: QueryStatus,
    /// Fetching, paused, or idle.
    pub fetch_status: FetchStatus,
    /// `status` is pending.
    pub is_pending: bool,
    /// `status` is success.
    pub is_success: bool,
    /// `status` is error.
    pub is_error: bool,
    /// Pending and fetching: the first load.
    pub is_loading: bool,
    /// `fetch_status` is fetching.
    pub is_fetching: bool,
    /// Fetching with data already present.
    pub is_refetching: bool,
    /// Failed with no data.
    pub is_loading_error: bool,
    /// Failed with data present.
    pub is_refetch_error: bool,
    /// `fetch_status` is paused.
    pub is_paused: bool,
    /// The data is the placeholder.
    pub is_placeholder_data: bool,
    /// The data is stale.
    pub is_stale: bool,
    /// The query has fetched at least once.
    pub is_fetched: bool,
    /// The query has fetched since this observer was created.
    pub is_fetched_after_mount: bool,
    /// The observer is enabled.
    pub is_enabled: bool,
}

impl<S, E> QueryObserverResult<S, E> {
    /// TanStack's `shallowEqualObjects`, comparing data and errors by pointer.
    pub fn shallow_eq(&self, other: &Self) -> bool {
        fn same<X>(a: &Option<Arc<X>>, b: &Option<Arc<X>>) -> bool {
            match (a, b) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
        }
        same(&self.data, &other.data)
            && same(&self.error, &other.error)
            && same(&self.failure_reason, &other.failure_reason)
            && self.data_updated_at == other.data_updated_at
            && self.error_updated_at == other.error_updated_at
            && self.error_update_count == other.error_update_count
            && self.failure_count == other.failure_count
            && self.status == other.status
            && self.fetch_status == other.fetch_status
            && self.is_placeholder_data == other.is_placeholder_data
            && self.is_stale == other.is_stale
            && self.is_fetched == other.is_fetched
            && self.is_fetched_after_mount == other.is_fetched_after_mount
            && self.is_enabled == other.is_enabled
    }
}

impl<S, E> Clone for QueryObserverResult<S, E> {
    fn clone(&self) -> Self {
        Self {
            data: self.data.clone(),
            data_updated_at: self.data_updated_at,
            error: self.error.clone(),
            error_updated_at: self.error_updated_at,
            error_update_count: self.error_update_count,
            failure_count: self.failure_count,
            failure_reason: self.failure_reason.clone(),
            status: self.status,
            fetch_status: self.fetch_status,
            is_pending: self.is_pending,
            is_success: self.is_success,
            is_error: self.is_error,
            is_loading: self.is_loading,
            is_fetching: self.is_fetching,
            is_refetching: self.is_refetching,
            is_loading_error: self.is_loading_error,
            is_refetch_error: self.is_refetch_error,
            is_paused: self.is_paused,
            is_placeholder_data: self.is_placeholder_data,
            is_stale: self.is_stale,
            is_fetched: self.is_fetched,
            is_fetched_after_mount: self.is_fetched_after_mount,
            is_enabled: self.is_enabled,
        }
    }
}

impl<S, E> fmt::Debug for QueryObserverResult<S, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QueryObserverResult")
            .field("has_data", &self.data.is_some())
            .field("has_error", &self.error.is_some())
            .field("status", &self.status)
            .field("fetch_status", &self.fetch_status)
            .field("failure_count", &self.failure_count)
            .field("is_stale", &self.is_stale)
            .field("is_placeholder_data", &self.is_placeholder_data)
            .finish()
    }
}

type Listener<S, E> = Arc<dyn Fn(&QueryObserverResult<S, E>) + Send + Sync>;

struct ObserverState<T, E, S> {
    options: QueryOptions<T, E, S>,
    query: Arc<Query<T, E>>,
    current: QueryObserverResult<S, E>,
    current_state_data: Option<Arc<T>>,
    select_fn: Option<SelectFn<T, S>>,
    select_result: Option<Arc<S>>,
    last_defined_data: Option<Arc<T>>,
    initial_counts: (u32, u32),
    listeners: Vec<(u64, Listener<S, E>)>,
    next_listener: u64,
    stale_generation: u64,
    interval_generation: u64,
    current_interval: Option<Duration>,
}

struct ObserverInner<T, E, S> {
    id: u64,
    client: QueryClient,
    me: Weak<ObserverInner<T, E, S>>,
    state: Mutex<ObserverState<T, E, S>>,
}

/// Watches one query and derives a result for one consumer.
///
/// Subscribing mounts it: the query may fetch, and timers start. Dropping the
/// last [`QuerySubscription`] unmounts it.
pub struct QueryObserver<T, E, S = T> {
    inner: Arc<ObserverInner<T, E, S>>,
}

impl<T, E, S> Clone for QueryObserver<T, E, S> {
    fn clone(&self) -> Self {
        Self { inner: self.inner.clone() }
    }
}

/// Keeps a listener subscribed until dropped.
#[must_use = "dropping the subscription unsubscribes"]
pub struct QuerySubscription {
    unsubscribe: Option<Box<dyn FnOnce() + Send + Sync>>,
}

impl QuerySubscription {
    pub(crate) fn new(f: impl FnOnce() + Send + Sync + 'static) -> Self {
        Self { unsubscribe: Some(Box::new(f)) }
    }
}

impl Drop for QuerySubscription {
    fn drop(&mut self) {
        if let Some(unsubscribe) = self.unsubscribe.take() {
            unsubscribe();
        }
    }
}

impl<T, E, S> QueryObserver<T, E, S>
where
    T: Send + Sync + 'static,
    E: Send + Sync + 'static,
    S: Send + Sync + 'static,
{
    /// An observer for `options`. It does nothing until subscribed.
    pub fn new(client: &QueryClient, options: QueryOptions<T, E, S>) -> Self {
        let query = client.build(&options);
        query.set_options(&options);
        let query_state = query.state();
        let inner = Arc::new_cyclic(|me| ObserverInner {
            id: client.shared.next_id(),
            client: client.clone(),
            me: me.clone(),
            state: Mutex::new(ObserverState {
                initial_counts: (query_state.data_update_count, query_state.error_update_count),
                current: empty_result(),
                options,
                query,
                current_state_data: None,
                select_fn: None,
                select_result: None,
                last_defined_data: None,
                listeners: Vec::new(),
                next_listener: 0,
                stale_generation: 0,
                interval_generation: 0,
                current_interval: None,
            }),
        });
        inner.update_result();
        Self { inner }
    }

    /// The latest result.
    pub fn get_current_result(&self) -> QueryObserverResult<S, E> {
        self.inner.state.lock().current.clone()
    }

    /// The query this observer watches.
    pub fn get_current_query(&self) -> Arc<Query<T, E>> {
        self.inner.state.lock().query.clone()
    }

    /// The current options.
    pub fn options(&self) -> QueryOptions<T, E, S> {
        self.inner.state.lock().options.clone()
    }

    /// Whether anything is subscribed.
    pub fn has_listeners(&self) -> bool {
        !self.inner.state.lock().listeners.is_empty()
    }

    /// Call `listener` with each new result until the subscription drops.
    pub fn subscribe(&self, listener: impl Fn(&QueryObserverResult<S, E>) + Send + Sync + 'static) -> QuerySubscription {
        let (id, first) = {
            let mut state = self.inner.state.lock();
            let id = state.next_listener;
            state.next_listener += 1;
            state.listeners.push((id, Arc::new(listener)));
            (id, state.listeners.len() == 1)
        };
        if first {
            self.inner.on_subscribe();
        }
        let weak = Arc::downgrade(&self.inner);
        QuerySubscription::new(move || {
            if let Some(inner) = weak.upgrade() {
                inner.unsubscribe(id);
            }
        })
    }

    /// Refetch, replacing a running fetch, and resolve with the new result.
    pub fn refetch(&self) -> BoxFuture<QueryObserverResult<S, E>> {
        let fetch = self.inner.execute_fetch(true);
        let inner = self.inner.clone();
        Box::pin(fetch.map(move |_| {
            inner.update_result();
            inner.state.lock().current.clone()
        }))
    }

    /// Replace the options, switching queries if the key changed.
    pub fn set_options(&self, options: QueryOptions<T, E, S>) {
        self.inner.set_options(options);
    }

    /// TanStack's `shouldFetchOnWindowFocus`.
    pub fn should_fetch_on_window_focus(&self) -> bool {
        self.inner.should_fetch_on_window_focus()
    }

    /// Unsubscribe every listener.
    pub fn destroy(&self) {
        self.inner.destroy();
    }
}

fn empty_result<S, E>() -> QueryObserverResult<S, E> {
    QueryObserverResult {
        data: None,
        data_updated_at: None,
        error: None,
        error_updated_at: None,
        error_update_count: 0,
        failure_count: 0,
        failure_reason: None,
        status: QueryStatus::Pending,
        fetch_status: FetchStatus::Idle,
        is_pending: true,
        is_success: false,
        is_error: false,
        is_loading: false,
        is_fetching: false,
        is_refetching: false,
        is_loading_error: false,
        is_refetch_error: false,
        is_paused: false,
        is_placeholder_data: false,
        is_stale: true,
        is_fetched: false,
        is_fetched_after_mount: false,
        is_enabled: true,
    }
}

impl<T, E, S> ObserverInner<T, E, S>
where
    T: Send + Sync + 'static,
    E: Send + Sync + 'static,
    S: Send + Sync + 'static,
{
    fn link(&self) -> Option<Arc<dyn ObserverLink<T, E>>> {
        self.me.upgrade().map(|me| me as Arc<dyn ObserverLink<T, E>>)
    }

    fn stale_time(&self, options: &QueryOptions<T, E, S>) -> Duration {
        options.stale_time.unwrap_or_else(|| self.client.shared.defaults().queries.stale_time)
    }

    fn now(&self) -> Instant {
        self.client.shared.runtime.now()
    }

    fn is_stale(&self, query: &Query<T, E>, options: &QueryOptions<T, E, S>) -> bool {
        options.enabled && query.is_stale_by_time(self.stale_time(options))
    }

    fn should_fetch_on(&self, query: &Query<T, E>, options: &QueryOptions<T, E, S>, value: RefetchOn) -> bool {
        if !options.enabled {
            return false;
        }
        match value {
            RefetchOn::Always => true,
            RefetchOn::Never => false,
            RefetchOn::IfStale => self.is_stale(query, options),
        }
    }

    fn should_fetch_on_mount(&self, query: &Query<T, E>, options: &QueryOptions<T, E, S>) -> bool {
        let state = query.state();
        let load = options.enabled && state.data.is_none() && !(state.status == QueryStatus::Error && !options.retry_on_mount);
        let refetch_on_mount = options.refetch_on_mount.unwrap_or_else(|| self.client.shared.defaults().queries.refetch_on_mount);
        load || (state.data.is_some() && self.should_fetch_on(query, options, refetch_on_mount))
    }

    fn create_result(&self, st: &mut ObserverState<T, E, S>, query: &Query<T, E>, state: &QueryState<T, E>) -> QueryObserverResult<S, E> {
        let options = &st.options;
        let mut status = state.status;
        let mut is_placeholder_data = false;
        let mut skip_select = false;
        let mut data: Option<Arc<T>> = state.data.clone();
        let mut selected: Option<Arc<S>> = None;

        if data.is_none()
            && status == QueryStatus::Pending
            && let Some(placeholder) = &options.placeholder_data
        {
            if st.current.is_placeholder_data {
                selected = st.current.data.clone();
                skip_select = true;
            } else {
                data = match placeholder {
                    PlaceholderData::Value(value) => Some(value.clone()),
                    PlaceholderData::Fn(f) => f(st.last_defined_data.as_ref()),
                };
            }
            if selected.is_some() || data.is_some() {
                status = QueryStatus::Success;
                is_placeholder_data = true;
            }
        }

        if !skip_select && let Some(data) = &data {
            selected = Some(match (&options.select, options.identity) {
                (Some(select), _) => {
                    let same_data = !is_placeholder_data && st.current_state_data.as_ref().is_some_and(|prev| Arc::ptr_eq(prev, data));
                    let same_fn = st.select_fn.as_ref().is_some_and(|f| Arc::ptr_eq(f, select));
                    match (&st.select_result, same_data && same_fn) {
                        (Some(result), true) => result.clone(),
                        _ => {
                            let result = select(data);
                            st.select_fn = Some(select.clone());
                            st.select_result = Some(result.clone());
                            result
                        }
                    }
                }
                (None, Some(identity)) => identity(data),
                (None, None) => unreachable!("options without select have identity"),
            });
        }

        let is_fetching = state.fetch_status == FetchStatus::Fetching;
        let is_pending = status == QueryStatus::Pending;
        let is_error = status == QueryStatus::Error;
        let has_data = selected.is_some();
        let stale_time = self.stale_time(options);
        let now = Some(self.now());
        let _ = query;
        QueryObserverResult {
            data: selected,
            data_updated_at: state.data_updated_at,
            error: state.error.clone(),
            error_updated_at: state.error_updated_at,
            error_update_count: state.error_update_count,
            failure_count: state.fetch_failure_count,
            failure_reason: state.fetch_failure_reason.clone(),
            status,
            fetch_status: state.fetch_status,
            is_pending,
            is_success: status == QueryStatus::Success,
            is_error,
            is_loading: is_pending && is_fetching,
            is_fetching,
            is_refetching: is_fetching && !is_pending,
            is_loading_error: is_error && !has_data,
            is_refetch_error: is_error && has_data,
            is_paused: state.fetch_status == FetchStatus::Paused,
            is_placeholder_data,
            is_stale: options.enabled && is_stale_by_time(state, stale_time, now),
            is_fetched: state.data_update_count > 0 || state.error_update_count > 0,
            is_fetched_after_mount: state.data_update_count > st.initial_counts.0 || state.error_update_count > st.initial_counts.1,
            is_enabled: options.enabled,
        }
    }

    fn update_result(&self) {
        let (listeners, result) = {
            let mut st = self.state.lock();
            let query = st.query.clone();
            let state = query.state();
            let next = self.create_result(&mut st, &query, &state);
            st.current_state_data = state.data.clone();
            if state.data.is_some() {
                st.last_defined_data = state.data.clone();
            }
            if next.shallow_eq(&st.current) && st.current.is_pending == next.is_pending {
                return;
            }
            st.current = next.clone();
            let listeners: Vec<_> = st.listeners.iter().map(|(_, l)| l.clone()).collect();
            (listeners, next)
        };
        for listener in listeners {
            listener(&result);
        }
    }

    fn on_subscribe(&self) {
        let Some(link) = self.link() else { return };
        let (query, options) = {
            let st = self.state.lock();
            (st.query.clone(), st.options.clone())
        };
        query.add_observer(link);
        if self.should_fetch_on_mount(&query, &options) {
            drop(self.execute_fetch(false));
        } else {
            self.update_result();
        }
        self.update_timers();
    }

    fn unsubscribe(&self, id: u64) {
        let empty = {
            let mut st = self.state.lock();
            st.listeners.retain(|(listener, _)| *listener != id);
            st.listeners.is_empty()
        };
        if empty {
            self.destroy();
        }
    }

    fn destroy(&self) {
        let query = {
            let mut st = self.state.lock();
            st.listeners.clear();
            st.stale_generation += 1;
            st.interval_generation += 1;
            st.query.clone()
        };
        query.remove_observer(self.id);
    }

    fn has_listeners(&self) -> bool {
        !self.state.lock().listeners.is_empty()
    }

    /// Point at the cached query for the current key, which may have been
    /// removed and rebuilt.
    fn update_query(&self) -> Arc<Query<T, E>> {
        let (options, previous, mounted) = {
            let st = self.state.lock();
            (st.options.clone(), st.query.clone(), !st.listeners.is_empty())
        };
        let query = self.client.build(&options);
        if Arc::ptr_eq(&query, &previous) {
            return query;
        }
        {
            let mut st = self.state.lock();
            let state = query.state();
            st.initial_counts = (state.data_update_count, state.error_update_count);
            st.query = query.clone();
        }
        if mounted {
            previous.remove_observer(self.id);
            if let Some(link) = self.link() {
                query.add_observer(link);
            }
        }
        query
    }

    fn execute_fetch(&self, cancel_refetch: bool) -> BoxFuture<()> {
        let query = self.update_query();
        let options = self.state.lock().options.clone();
        query.set_options(&options);
        Box::pin(query.fetch(cancel_refetch).map(|_| ()))
    }

    fn set_options(&self, options: QueryOptions<T, E, S>) {
        let (prev_options, prev_query) = {
            let mut st = self.state.lock();
            let prev = std::mem::replace(&mut st.options, options);
            (prev, st.query.clone())
        };
        let query = self.update_query();
        let options = self.state.lock().options.clone();
        query.set_options(&options);
        let mounted = self.has_listeners();
        let query_changed = !Arc::ptr_eq(&query, &prev_query);
        if mounted && (query_changed || !prev_options.enabled) && self.is_stale(&query, &options) {
            drop(self.execute_fetch(false));
        }
        self.update_result();
        if mounted
            && (query_changed || options.enabled != prev_options.enabled || self.stale_time(&options) != self.stale_time(&prev_options))
        {
            self.update_stale_timeout();
        }
        if mounted
            && (query_changed || options.enabled != prev_options.enabled || options.refetch_interval != self.state.lock().current_interval)
        {
            self.update_refetch_interval();
        }
    }

    fn update_timers(&self) {
        self.update_stale_timeout();
        self.update_refetch_interval();
    }

    fn update_stale_timeout(&self) {
        let (generation, at) = {
            let mut st = self.state.lock();
            st.stale_generation += 1;
            let stale_time = self.stale_time(&st.options);
            if st.current.is_stale || stale_time == Duration::MAX {
                return;
            }
            let Some(updated_at) = st.current.data_updated_at else {
                return;
            };
            let Some(at) = add_duration(updated_at, stale_time + Duration::from_millis(1)) else {
                return;
            };
            (st.stale_generation, at)
        };
        let runtime = self.client.shared.runtime.clone();
        let weak = self.me.clone();
        runtime.clone().spawn(Box::pin(async move {
            runtime.sleep_until(at).await;
            if let Some(inner) = weak.upgrade() {
                let fire = {
                    let st = inner.state.lock();
                    st.stale_generation == generation && !st.current.is_stale
                };
                if fire {
                    inner.update_result();
                }
            }
        }));
    }

    fn update_refetch_interval(&self) {
        let (generation, interval, in_background) = {
            let mut st = self.state.lock();
            st.interval_generation += 1;
            st.current_interval = st.options.refetch_interval;
            let Some(interval) = st.options.refetch_interval.filter(|i| !i.is_zero()) else {
                return;
            };
            if !st.options.enabled {
                return;
            }
            (st.interval_generation, interval, st.options.refetch_interval_in_background)
        };
        let runtime = self.client.shared.runtime.clone();
        let weak = self.me.clone();
        runtime.clone().spawn(Box::pin(async move {
            loop {
                let Some(at) = add_duration(runtime.now(), interval) else {
                    return;
                };
                runtime.sleep_until(at).await;
                let Some(inner) = weak.upgrade() else { return };
                if inner.state.lock().interval_generation != generation {
                    return;
                }
                if in_background || inner.client.is_focused() {
                    drop(inner.execute_fetch(false));
                }
            }
        }));
    }
}

impl<T, E, S> ObserverLink<T, E> for ObserverInner<T, E, S>
where
    T: Send + Sync + 'static,
    E: Send + Sync + 'static,
    S: Send + Sync + 'static,
{
    fn id(&self) -> u64 {
        self.id
    }

    fn on_query_update(&self) {
        self.update_result();
        if self.has_listeners() {
            self.update_timers();
        }
    }

    fn is_enabled(&self) -> bool {
        self.state.lock().options.enabled
    }

    fn current_is_stale(&self) -> bool {
        self.state.lock().current.is_stale
    }

    fn should_fetch_on_window_focus(&self) -> bool {
        let (query, options) = {
            let st = self.state.lock();
            (st.query.clone(), st.options.clone())
        };
        let value = options.refetch_on_window_focus.unwrap_or_else(|| self.client.shared.defaults().queries.refetch_on_window_focus);
        self.should_fetch_on(&query, &options, value)
    }

    fn should_fetch_on_reconnect(&self) -> bool {
        let (query, options) = {
            let st = self.state.lock();
            (st.query.clone(), st.options.clone())
        };
        let value = options.refetch_on_reconnect.unwrap_or_else(|| self.client.shared.defaults().queries.refetch_on_reconnect);
        self.should_fetch_on(&query, &options, value)
    }

    fn refetch_in_background(&self) {
        drop(self.execute_fetch(false));
    }

    fn query_fn(&self) -> Option<QueryFn<T, E>> {
        self.state.lock().options.query_fn.clone()
    }
}

#[cfg(test)]
#[path = "observer.test.rs"]
mod tests;
