//! One cached query, TanStack's `Query` class.

use std::any::Any;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use futures::FutureExt as _;
use futures::channel::oneshot;
use parking_lot::Mutex;
use swr_core::Instant;

use super::client::ClientShared;
use super::key::{Key, QueryKey};
use super::options::{CompareFn, QueryOptions};
use super::retryer::{self, RetryConfig, RetryControl, RetryHooks, RetryOutcome};
use super::types::{
    AbortSignal, BoxFuture, CancelOptions, CancelledError, FetchStatus, InitialData, NetworkMode, QueryError, QueryFn,
    QueryFunctionContext, QueryState, QueryStatus, Retry, RetryDelay, add_duration,
};

pub(crate) type FetchResult<T, E> = Result<Arc<T>, QueryError<E>>;
type Waiter<T, E> = oneshot::Sender<FetchResult<T, E>>;

/// What a query keeps from its options.
pub(crate) struct QueryConfig<T, E> {
    pub query_fn: Option<QueryFn<T, E>>,
    pub retry: Option<Retry<E>>,
    pub retry_delay: Option<RetryDelay<E>>,
    pub network_mode: Option<NetworkMode>,
    pub initial_data: Option<InitialData<T>>,
    pub initial_data_updated_at: Option<Instant>,
    pub structural_sharing: Option<CompareFn<T>>,
}

impl<T, E> QueryConfig<T, E> {
    pub fn from_options<S>(options: &QueryOptions<T, E, S>) -> Self {
        Self {
            query_fn: options.query_fn.clone(),
            retry: options.retry.clone(),
            retry_delay: options.retry_delay.clone(),
            network_mode: options.network_mode,
            initial_data: options.initial_data.clone(),
            initial_data_updated_at: options.initial_data_updated_at,
            structural_sharing: options.structural_sharing.clone(),
        }
    }
}

/// The observer side of a query, called without the query's lock held.
pub(crate) trait ObserverLink<T, E>: Send + Sync {
    fn id(&self) -> u64;
    fn on_query_update(&self);
    fn is_enabled(&self) -> bool;
    fn current_is_stale(&self) -> bool;
    fn should_fetch_on_window_focus(&self) -> bool;
    fn should_fetch_on_reconnect(&self) -> bool;
    fn refetch_in_background(&self);
    fn query_fn(&self) -> Option<QueryFn<T, E>>;
}

struct Inflight<T, E> {
    id: u64,
    waiters: Vec<Waiter<T, E>>,
    _cancel: oneshot::Sender<()>,
    abort: AbortSignal,
    control: RetryControl,
}

struct Inner<T, E> {
    state: QueryState<T, E>,
    initial_state: QueryState<T, E>,
    revert_state: Option<QueryState<T, E>>,
    config: QueryConfig<T, E>,
    gc_time: Option<Duration>,
    gc_generation: u64,
    observers: Vec<Arc<dyn ObserverLink<T, E>>>,
    fetch: Option<Inflight<T, E>>,
    next_fetch: u64,
    signal_consumed: Arc<AtomicBool>,
}

/// A cached query: its key, state, and running fetch.
pub struct Query<T, E> {
    key: QueryKey<T, E>,
    client: Weak<ClientShared>,
    me: Weak<Query<T, E>>,
    inner: Mutex<Inner<T, E>>,
}

impl<T, E> Query<T, E>
where
    T: Send + Sync + 'static,
    E: Send + Sync + 'static,
{
    pub(crate) fn new<S>(client: &Arc<ClientShared>, options: &QueryOptions<T, E, S>) -> Arc<Self> {
        let config = QueryConfig::from_options(options);
        let initial = config.initial_data.as_ref().and_then(InitialData::resolve);
        let updated_at = config.initial_data_updated_at.unwrap_or_else(|| client.runtime.now());
        let state = QueryState::new(initial, Some(updated_at));
        let query = Arc::new_cyclic(|me| Self {
            key: options.query_key.clone(),
            client: Arc::downgrade(client),
            me: me.clone(),
            inner: Mutex::new(Inner {
                initial_state: state.clone(),
                state,
                revert_state: None,
                config,
                gc_time: None,
                gc_generation: 0,
                observers: Vec::new(),
                fetch: None,
                next_fetch: 0,
                signal_consumed: Arc::new(AtomicBool::new(false)),
            }),
        });
        query.set_options(options);
        query.schedule_gc();
        query
    }

    /// The query's key.
    pub fn query_key(&self) -> &QueryKey<T, E> {
        &self.key
    }

    /// A copy of the current state.
    pub fn state(&self) -> QueryState<T, E> {
        self.inner.lock().state.clone()
    }

    /// The number of subscribed observers.
    pub fn observers_count(&self) -> usize {
        self.inner.lock().observers.len()
    }

    /// The current gc time.
    pub fn gc_time(&self) -> Option<Duration> {
        self.inner.lock().gc_time
    }

    fn client(&self) -> Option<Arc<ClientShared>> {
        self.client.upgrade()
    }

    fn now(&self) -> Option<Instant> {
        self.client().map(|client| client.runtime.now())
    }

    fn observers(&self) -> Vec<Arc<dyn ObserverLink<T, E>>> {
        self.inner.lock().observers.clone()
    }

    fn notify(&self) {
        for observer in self.observers() {
            observer.on_query_update();
        }
    }

    /// TanStack's `setOptions`: take the options, keep the longest gc time, and
    /// apply initial data if the query has none.
    pub fn set_options<S>(&self, options: &QueryOptions<T, E, S>) {
        let Some(client) = self.client() else { return };
        let default_gc = client.defaults().queries.gc_time;
        let now = client.runtime.now();
        let mut inner = self.inner.lock();
        inner.config = QueryConfig::from_options(options);
        let new_gc = options.gc_time.unwrap_or(default_gc);
        inner.gc_time = Some(inner.gc_time.map_or(new_gc, |gc| gc.max(new_gc)));
        if inner.state.data.is_none()
            && let Some(data) = inner.config.initial_data.as_ref().and_then(InitialData::resolve)
        {
            let updated_at = inner.config.initial_data_updated_at.unwrap_or(now);
            let default_state = QueryState::new(Some(data.clone()), Some(updated_at));
            set_success(&mut inner.state, data, updated_at, true);
            inner.revert_state = Some(inner.state.clone());
            inner.initial_state = default_state;
        }
    }

    /// Set data as if it was fetched, TanStack's `setData`.
    pub fn set_data(&self, data: T, updated_at: Option<Instant>) -> Arc<T> {
        let mut data = Arc::new(data);
        if let Some(now) = self.now() {
            {
                let mut inner = self.inner.lock();
                data = replace_data(&inner, data);
                set_success(&mut inner.state, data.clone(), updated_at.unwrap_or(now), true);
                inner.revert_state = Some(inner.state.clone());
            }
            self.notify();
        }
        data
    }

    /// Replace the whole state, TanStack's `setState`.
    pub fn set_state(&self, state: QueryState<T, E>) {
        self.inner.lock().state = state;
        self.notify();
    }

    /// Mark the data stale.
    pub fn invalidate(&self) {
        let changed = {
            let mut inner = self.inner.lock();
            let changed = !inner.state.is_invalidated;
            inner.state.is_invalidated = true;
            changed
        };
        if changed {
            self.notify();
        }
    }

    /// Whether the data is older than `stale_time`, or missing, or invalidated.
    pub fn is_stale_by_time(&self, stale_time: Duration) -> bool {
        let now = self.now();
        let inner = self.inner.lock();
        is_stale_by_time(&inner.state, stale_time, now)
    }

    /// Whether any observer is enabled.
    pub fn is_active(&self) -> bool {
        self.observers().iter().any(|observer| observer.is_enabled())
    }

    /// TanStack's `isDisabled`.
    pub fn is_disabled(&self) -> bool {
        let observers = self.observers();
        if !observers.is_empty() {
            return !observers.iter().any(|observer| observer.is_enabled());
        }
        let inner = self.inner.lock();
        inner.state.data_update_count + inner.state.error_update_count == 0
    }

    /// TanStack's `isStale`: observers decide when there are any.
    pub fn is_stale(&self) -> bool {
        let observers = self.observers();
        if !observers.is_empty() {
            return observers.iter().any(|observer| observer.current_is_stale());
        }
        let inner = self.inner.lock();
        inner.state.data.is_none() || inner.state.is_invalidated
    }

    pub(crate) fn add_observer(&self, observer: Arc<dyn ObserverLink<T, E>>) {
        let mut inner = self.inner.lock();
        if inner.observers.iter().all(|o| o.id() != observer.id()) {
            inner.observers.push(observer);
            inner.gc_generation += 1;
        }
    }

    pub(crate) fn remove_observer(&self, id: u64) {
        let mut cancel = false;
        {
            let mut inner = self.inner.lock();
            let before = inner.observers.len();
            inner.observers.retain(|o| o.id() != id);
            if inner.observers.len() == before {
                return;
            }
            if inner.observers.is_empty()
                && let Some(fetch) = &inner.fetch
            {
                if inner.signal_consumed.load(Ordering::SeqCst) {
                    cancel = true;
                } else {
                    fetch.control.retry_cancelled.store(true, Ordering::SeqCst);
                }
            }
        }
        if cancel {
            self.cancel(CancelOptions { revert: true, silent: false });
        }
        if self.observers_count() == 0 {
            self.schedule_gc();
        }
    }

    /// Fetch, or join the running fetch. With `cancel_refetch`, a running
    /// fetch for a query with data is replaced.
    pub fn fetch(&self, cancel_refetch: bool) -> BoxFuture<FetchResult<T, E>> {
        let Some(me) = self.me.upgrade() else {
            return ready(Err(QueryError::Cancelled(CancelledError::default())));
        };
        let Some(client) = self.client() else {
            return ready(Err(QueryError::Cancelled(CancelledError::default())));
        };
        let (tx, rx) = oneshot::channel();
        let receive = Box::pin(rx.map(|result| result.unwrap_or(Err(QueryError::Cancelled(CancelledError::default())))));

        let mut waiters = Vec::new();
        {
            let mut inner = self.inner.lock();
            if inner.fetch.is_some() {
                if inner.state.data.is_some() && cancel_refetch {
                    // Silent cancel: the new fetch takes over the waiters.
                    let fetch = inner.fetch.take().expect("checked above");
                    fetch.abort.abort();
                    waiters = fetch.waiters;
                } else {
                    let fetch = inner.fetch.as_mut().expect("checked above");
                    fetch.control.retry_cancelled.store(false, Ordering::SeqCst);
                    fetch.waiters.push(tx);
                    return receive;
                }
            }
        }

        // Use the first observer's query function if the query has none.
        if self.inner.lock().config.query_fn.is_none()
            && let Some(query_fn) = self.observers().iter().find_map(|o| o.query_fn())
        {
            self.inner.lock().config.query_fn = Some(query_fn);
        }

        let defaults = client.defaults().queries;
        let mut notify = false;
        {
            let mut inner = self.inner.lock();
            let Some(query_fn) = inner.config.query_fn.clone() else {
                drop(inner);
                for waiter in waiters {
                    let _ = waiter.send(Err(QueryError::MissingQueryFn));
                }
                return ready(Err(QueryError::MissingQueryFn));
            };
            let network_mode = inner.config.network_mode.unwrap_or(defaults.network_mode);
            inner.revert_state = Some(inner.state.clone());
            if inner.state.fetch_status == FetchStatus::Idle {
                let paused = !retryer::can_fetch(&client, network_mode);
                let state = &mut inner.state;
                state.fetch_failure_count = 0;
                state.fetch_failure_reason = None;
                state.fetch_status = if paused { FetchStatus::Paused } else { FetchStatus::Fetching };
                if state.data.is_none() {
                    state.error = None;
                    state.status = QueryStatus::Pending;
                }
                notify = true;
            }

            inner.next_fetch += 1;
            let id = inner.next_fetch;
            let (cancel_tx, cancel_rx) = oneshot::channel();
            let abort = AbortSignal::default();
            let control = RetryControl::default();
            waiters.push(tx);
            inner.fetch = Some(Inflight { id, waiters, _cancel: cancel_tx, abort: abort.clone(), control: control.clone() });

            let key = self.key.clone();
            let consumed = inner.signal_consumed.clone();
            let run_fn = query_fn.clone();
            let run: Box<dyn Fn() -> BoxFuture<Result<T, E>> + Send + Sync> = Box::new(move || {
                consumed.store(false, Ordering::SeqCst);
                let cx = QueryFunctionContext::new(key.clone(), abort.clone(), consumed.clone());
                run_fn(cx)
            });
            let weak = self.me.clone();
            let on_fail = {
                let weak = weak.clone();
                Box::new(move |count: u32, error: &Arc<E>| {
                    if let Some(query) = weak.upgrade() {
                        query.on_fail(id, count, error.clone());
                    }
                })
            };
            let on_pause = {
                let weak = weak.clone();
                Box::new(move || {
                    if let Some(query) = weak.upgrade() {
                        query.set_fetch_status(id, FetchStatus::Paused);
                    }
                })
            };
            let on_continue = {
                let weak = weak.clone();
                Box::new(move || {
                    if let Some(query) = weak.upgrade() {
                        query.set_fetch_status(id, FetchStatus::Fetching);
                    }
                })
            };
            let config = RetryConfig {
                run,
                retry: inner.config.retry.clone().unwrap_or(Retry::Count(defaults.retry)),
                retry_delay: inner.config.retry_delay.clone().or(defaults.retry_delay.map(RetryDelay::Fixed)),
                network_mode,
                client: client.clone(),
                control,
                hooks: RetryHooks { on_fail, on_pause, on_continue },
            };
            let task_query = me.clone();
            client.runtime.spawn(Box::pin(async move {
                match retryer::run(config, cancel_rx).await {
                    RetryOutcome::Ok(value) => task_query.finish_ok(id, value),
                    RetryOutcome::Err(error) => task_query.finish_err(id, error),
                    RetryOutcome::Cancelled => {}
                }
            }));
        }
        if notify {
            self.notify();
        }
        receive
    }

    fn on_fail(&self, id: u64, count: u32, error: Arc<E>) {
        {
            let mut inner = self.inner.lock();
            if inner.fetch.as_ref().map(|f| f.id) != Some(id) {
                return;
            }
            inner.state.fetch_failure_count = count;
            inner.state.fetch_failure_reason = Some(error);
        }
        self.notify();
    }

    fn set_fetch_status(&self, id: u64, status: FetchStatus) {
        {
            let mut inner = self.inner.lock();
            if inner.fetch.as_ref().map(|f| f.id) != Some(id) {
                return;
            }
            inner.state.fetch_status = status;
        }
        self.notify();
    }

    fn finish_ok(&self, id: u64, value: T) {
        let Some(now) = self.now() else { return };
        let mut data = Arc::new(value);
        let waiters = {
            let mut inner = self.inner.lock();
            if inner.fetch.as_ref().map(|f| f.id) != Some(id) {
                return;
            }
            let fetch = inner.fetch.take().expect("checked above");
            data = replace_data(&inner, data);
            set_success(&mut inner.state, data.clone(), now, false);
            inner.revert_state = None;
            fetch.waiters
        };
        self.notify();
        for waiter in waiters {
            let _ = waiter.send(Ok(data.clone()));
        }
        self.schedule_gc();
    }

    fn finish_err(&self, id: u64, error: Arc<E>) {
        let Some(now) = self.now() else { return };
        let waiters = {
            let mut inner = self.inner.lock();
            if inner.fetch.as_ref().map(|f| f.id) != Some(id) {
                return;
            }
            let fetch = inner.fetch.take().expect("checked above");
            let state = &mut inner.state;
            state.error = Some(error.clone());
            state.error_update_count += 1;
            state.error_updated_at = Some(now);
            state.fetch_failure_count += 1;
            state.fetch_failure_reason = Some(error.clone());
            state.fetch_status = FetchStatus::Idle;
            state.status = QueryStatus::Error;
            fetch.waiters
        };
        self.notify();
        for waiter in waiters {
            let _ = waiter.send(Err(QueryError::Failed(error.clone())));
        }
        self.schedule_gc();
    }

    /// Cancel the running fetch, if any.
    pub fn cancel(&self, options: CancelOptions) {
        let (waiters, data, changed) = {
            let mut inner = self.inner.lock();
            let Some(fetch) = inner.fetch.take() else {
                return;
            };
            fetch.abort.abort();
            let mut changed = false;
            if options.revert {
                if let Some(revert) = inner.revert_state.take() {
                    inner.state = revert;
                }
                inner.state.fetch_status = FetchStatus::Idle;
                changed = true;
            } else if !options.silent {
                inner.state.fetch_status = FetchStatus::Idle;
                changed = true;
            }
            (fetch.waiters, inner.state.data.clone(), changed)
        };
        if changed {
            self.notify();
        }
        let cancelled = CancelledError { revert: options.revert, silent: options.silent };
        for waiter in waiters {
            let result = match (&data, options.revert && !options.silent) {
                (Some(data), true) => Ok(data.clone()),
                _ => Err(QueryError::Cancelled(cancelled)),
            };
            let _ = waiter.send(result);
        }
        self.schedule_gc();
    }

    pub(crate) fn destroy(&self) {
        self.inner.lock().gc_generation += 1;
        self.cancel(CancelOptions { revert: false, silent: true });
    }

    /// Cancel and return to the initial state.
    pub fn reset(&self) {
        self.destroy();
        let initial = self.inner.lock().initial_state.clone();
        self.set_state(initial);
    }

    pub(crate) fn on_focus(&self) {
        if let Some(observer) = self.observers().into_iter().find(|o| o.should_fetch_on_window_focus()) {
            observer.refetch_in_background();
        }
        self.resume();
    }

    pub(crate) fn on_online(&self) {
        if let Some(observer) = self.observers().into_iter().find(|o| o.should_fetch_on_reconnect()) {
            observer.refetch_in_background();
        }
        self.resume();
    }

    fn resume(&self) {
        let control = self.inner.lock().fetch.as_ref().map(|f| f.control.clone());
        if let Some(control) = control {
            control.resume();
        }
    }

    pub(crate) fn schedule_gc(&self) {
        let Some(client) = self.client() else { return };
        let (generation, gc_time) = {
            let mut inner = self.inner.lock();
            inner.gc_generation += 1;
            (inner.gc_generation, inner.gc_time.unwrap_or(Duration::ZERO))
        };
        let runtime = client.runtime.clone();
        let Some(at) = add_duration(runtime.now(), gc_time) else {
            return;
        };
        let weak = self.me.clone();
        runtime.clone().spawn(Box::pin(async move {
            runtime.sleep_until(at).await;
            if let Some(query) = weak.upgrade() {
                query.optional_remove(generation);
            }
        }));
    }

    fn optional_remove(&self, generation: u64) {
        let removable = {
            let inner = self.inner.lock();
            inner.gc_generation == generation && inner.observers.is_empty() && inner.state.fetch_status == FetchStatus::Idle
        };
        if removable && let (Some(client), Some(me)) = (self.client(), self.me.upgrade()) {
            client.cache.remove(&(me as Arc<dyn ErasedQuery>));
        }
    }
}

/// TanStack's `replaceData`: keep the old data if it is equal.
fn replace_data<T, E>(inner: &Inner<T, E>, data: Arc<T>) -> Arc<T> {
    match (&inner.config.structural_sharing, &inner.state.data) {
        (Some(eq), Some(old)) if eq(old, &data) => old.clone(),
        _ => data,
    }
}

pub(crate) fn set_success<T, E>(state: &mut QueryState<T, E>, data: Arc<T>, updated_at: Instant, manual: bool) {
    state.data = Some(data);
    state.data_update_count += 1;
    state.data_updated_at = Some(updated_at);
    state.error = None;
    state.is_invalidated = false;
    state.status = QueryStatus::Success;
    if !manual {
        state.fetch_status = FetchStatus::Idle;
        state.fetch_failure_count = 0;
        state.fetch_failure_reason = None;
    }
}

pub(crate) fn is_stale_by_time<T, E>(state: &QueryState<T, E>, stale_time: Duration, now: Option<Instant>) -> bool {
    let Some(updated_at) = state.data_updated_at.filter(|_| state.data.is_some()) else {
        return true;
    };
    if state.is_invalidated {
        return true;
    }
    match (add_duration(updated_at, stale_time), now) {
        (Some(stale_at), Some(now)) => now >= stale_at,
        _ => false,
    }
}

fn ready<T: Send + 'static>(value: T) -> BoxFuture<T> {
    Box::pin(futures::future::ready(value))
}

/// A read-only view of any cached query, for filter predicates.
pub trait CachedQuery: Send + Sync {
    /// The untyped key.
    fn key(&self) -> &Key;
    /// Pending, error, or success.
    fn status(&self) -> QueryStatus;
    /// Fetching, paused, or idle.
    fn fetch_status(&self) -> FetchStatus;
    /// Whether any observer is enabled.
    fn is_active(&self) -> bool;
    /// TanStack's `isStale`.
    fn is_stale(&self) -> bool;
    /// TanStack's `isDisabled`.
    fn is_disabled(&self) -> bool;
    /// Whether the query was invalidated.
    fn is_invalidated(&self) -> bool;
    /// The number of subscribed observers.
    fn observers_count(&self) -> usize;
    /// When data was last set.
    fn data_updated_at(&self) -> Option<Instant>;
}

pub(crate) trait ErasedQuery: CachedQuery {
    fn as_any(self: Arc<Self>) -> Arc<dyn Any + Send + Sync>;
    fn types(&self) -> std::any::TypeId;
    fn invalidate_erased(&self);
    fn refetch_erased(&self, cancel_refetch: bool) -> BoxFuture<()>;
    fn cancel_erased(&self, options: CancelOptions);
    fn destroy_erased(&self);
    fn reset_erased(&self);
    fn on_focus_erased(&self);
    fn on_online_erased(&self);
}

impl<T, E> CachedQuery for Query<T, E>
where
    T: Send + Sync + 'static,
    E: Send + Sync + 'static,
{
    fn key(&self) -> &Key {
        self.key.key()
    }
    fn status(&self) -> QueryStatus {
        self.inner.lock().state.status
    }
    fn fetch_status(&self) -> FetchStatus {
        self.inner.lock().state.fetch_status
    }
    fn is_active(&self) -> bool {
        Query::is_active(self)
    }
    fn is_stale(&self) -> bool {
        Query::is_stale(self)
    }
    fn is_disabled(&self) -> bool {
        Query::is_disabled(self)
    }
    fn is_invalidated(&self) -> bool {
        self.inner.lock().state.is_invalidated
    }
    fn observers_count(&self) -> usize {
        Query::observers_count(self)
    }
    fn data_updated_at(&self) -> Option<Instant> {
        self.inner.lock().state.data_updated_at
    }
}

impl<T, E> ErasedQuery for Query<T, E>
where
    T: Send + Sync + 'static,
    E: Send + Sync + 'static,
{
    fn as_any(self: Arc<Self>) -> Arc<dyn Any + Send + Sync> {
        self
    }
    fn types(&self) -> std::any::TypeId {
        std::any::TypeId::of::<(T, E)>()
    }
    fn invalidate_erased(&self) {
        self.invalidate();
    }
    fn refetch_erased(&self, cancel_refetch: bool) -> BoxFuture<()> {
        let fetch = self.fetch(cancel_refetch);
        if self.fetch_status() == FetchStatus::Paused {
            return ready(());
        }
        Box::pin(fetch.map(|_| ()))
    }
    fn cancel_erased(&self, options: CancelOptions) {
        self.cancel(options);
    }
    fn destroy_erased(&self) {
        self.destroy();
    }
    fn reset_erased(&self) {
        self.reset();
    }
    fn on_focus_erased(&self) {
        self.on_focus();
    }
    fn on_online_erased(&self) {
        self.on_online();
    }
}

#[cfg(test)]
#[path = "query.test.rs"]
mod tests;
