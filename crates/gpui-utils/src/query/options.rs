//! Query options, TanStack's `QueryObserverOptions`.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use swr_core::Instant;

use super::key::QueryKey;
use super::types::{InitialData, NetworkMode, PlaceholderData, QueryFn, QueryFunctionContext, RefetchOn, Retry, RetryDelay};

pub(crate) type SelectFn<T, S> = Arc<dyn Fn(&Arc<T>) -> Arc<S> + Send + Sync>;
pub(crate) type IdentityFn<T, S> = fn(&Arc<T>) -> Arc<S>;
pub(crate) type CompareFn<T> = Arc<dyn Fn(&T, &T) -> bool + Send + Sync>;

/// Options for a query and its observers.
///
/// `T` is the query function's data, `E` its error, and `S` the data after `select`.
pub struct QueryOptions<T, E, S = T> {
    pub(crate) query_key: QueryKey<T, E>,
    pub(crate) query_fn: Option<QueryFn<T, E>>,
    pub(crate) enabled: bool,
    pub(crate) stale_time: Option<Duration>,
    pub(crate) gc_time: Option<Duration>,
    pub(crate) retry: Option<Retry<E>>,
    pub(crate) retry_delay: Option<RetryDelay<E>>,
    pub(crate) retry_on_mount: bool,
    pub(crate) select: Option<SelectFn<T, S>>,
    pub(crate) identity: Option<IdentityFn<T, S>>,
    pub(crate) placeholder_data: Option<PlaceholderData<T>>,
    pub(crate) initial_data: Option<InitialData<T>>,
    pub(crate) initial_data_updated_at: Option<Instant>,
    pub(crate) refetch_on_mount: Option<RefetchOn>,
    pub(crate) refetch_on_window_focus: Option<RefetchOn>,
    pub(crate) refetch_on_reconnect: Option<RefetchOn>,
    pub(crate) refetch_interval: Option<Duration>,
    pub(crate) refetch_interval_in_background: bool,
    pub(crate) network_mode: Option<NetworkMode>,
    pub(crate) structural_sharing: Option<CompareFn<T>>,
}

impl<T, E> QueryOptions<T, E, T>
where
    T: Send + Sync + 'static,
    E: Send + Sync + 'static,
{
    /// Options with a key and a query function.
    pub fn new<F, Fut>(query_key: QueryKey<T, E>, query_fn: F) -> Self
    where
        F: Fn(QueryFunctionContext<T, E>) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<T, E>> + Send + 'static,
    {
        Self::key(query_key).query_fn(query_fn)
    }

    /// Options with only a key, for a query fed by `set_query_data` or another observer.
    pub fn key(query_key: QueryKey<T, E>) -> Self {
        Self {
            query_key,
            query_fn: None,
            enabled: true,
            stale_time: None,
            gc_time: None,
            retry: None,
            retry_delay: None,
            retry_on_mount: true,
            select: None,
            identity: Some(Arc::clone),
            placeholder_data: None,
            initial_data: None,
            initial_data_updated_at: None,
            refetch_on_mount: None,
            refetch_on_window_focus: None,
            refetch_on_reconnect: None,
            refetch_interval: None,
            refetch_interval_in_background: false,
            network_mode: None,
            structural_sharing: None,
        }
    }
}

impl<T, E, S> QueryOptions<T, E, S>
where
    T: Send + Sync + 'static,
    E: Send + Sync + 'static,
    S: Send + Sync + 'static,
{
    /// The query's key.
    pub fn query_key(&self) -> &QueryKey<T, E> {
        &self.query_key
    }

    /// Set the query function.
    pub fn query_fn<F, Fut>(mut self, query_fn: F) -> Self
    where
        F: Fn(QueryFunctionContext<T, E>) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<T, E>> + Send + 'static,
    {
        self.query_fn = Some(Arc::new(move |cx| Box::pin(query_fn(cx))));
        self
    }

    /// Whether the query runs automatically. Default: `true`.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// How long data stays fresh. [`STALE_NEVER`](super::STALE_NEVER) is TanStack's `Infinity`.
    pub fn stale_time(mut self, stale_time: Duration) -> Self {
        self.stale_time = Some(stale_time);
        self
    }

    /// How long an unused query stays cached. [`GC_NEVER`](super::GC_NEVER) is `Infinity`.
    pub fn gc_time(mut self, gc_time: Duration) -> Self {
        self.gc_time = Some(gc_time);
        self
    }

    /// Retries for a failed fetch: a count, a bool, or [`Retry::when`].
    pub fn retry(mut self, retry: impl Into<Retry<E>>) -> Self {
        self.retry = Some(retry.into());
        self
    }

    /// The delay before each retry.
    pub fn retry_delay(mut self, retry_delay: impl Into<RetryDelay<E>>) -> Self {
        self.retry_delay = Some(retry_delay.into());
        self
    }

    /// Whether a query in error state fetches again on mount. Default: `true`.
    pub fn retry_on_mount(mut self, retry_on_mount: bool) -> Self {
        self.retry_on_mount = retry_on_mount;
        self
    }

    /// Transform the data for observers. The result is memoized while the data
    /// and the selector stay the same.
    pub fn select<S2, F>(self, select: F) -> QueryOptions<T, E, S2>
    where
        S2: Send + Sync + 'static,
        F: Fn(&T) -> S2 + Send + Sync + 'static,
    {
        let select: SelectFn<T, S2> = Arc::new(move |data: &Arc<T>| Arc::new(select(data)));
        self.with_select(Some(select))
    }

    pub(crate) fn with_select<S2>(self, select: Option<SelectFn<T, S2>>) -> QueryOptions<T, E, S2> {
        QueryOptions {
            query_key: self.query_key,
            query_fn: self.query_fn,
            enabled: self.enabled,
            stale_time: self.stale_time,
            gc_time: self.gc_time,
            retry: self.retry,
            retry_delay: self.retry_delay,
            retry_on_mount: self.retry_on_mount,
            select,
            identity: None,
            placeholder_data: self.placeholder_data,
            initial_data: self.initial_data,
            initial_data_updated_at: self.initial_data_updated_at,
            refetch_on_mount: self.refetch_on_mount,
            refetch_on_window_focus: self.refetch_on_window_focus,
            refetch_on_reconnect: self.refetch_on_reconnect,
            refetch_interval: self.refetch_interval,
            refetch_interval_in_background: self.refetch_interval_in_background,
            network_mode: self.network_mode,
            structural_sharing: self.structural_sharing,
        }
    }

    /// Data to show while the query is pending, without caching it.
    pub fn placeholder_data(mut self, placeholder: impl Into<PlaceholderData<T>>) -> Self {
        self.placeholder_data = Some(placeholder.into());
        self
    }

    /// Data to cache when the query is created.
    pub fn initial_data(mut self, data: T) -> Self {
        self.initial_data = Some(InitialData::Value(Arc::new(data)));
        self
    }

    /// Initial data from a function, called when the query is created.
    pub fn initial_data_fn(mut self, f: impl Fn() -> Option<T> + Send + Sync + 'static) -> Self {
        self.initial_data = Some(InitialData::Fn(Arc::new(f)));
        self
    }

    /// When the initial data was fetched. Default: now.
    pub fn initial_data_updated_at(mut self, at: Instant) -> Self {
        self.initial_data_updated_at = Some(at);
        self
    }

    /// Whether to refetch when an observer subscribes.
    pub fn refetch_on_mount(mut self, value: impl Into<RefetchOn>) -> Self {
        self.refetch_on_mount = Some(value.into());
        self
    }

    /// Whether to refetch when the window regains focus.
    pub fn refetch_on_window_focus(mut self, value: impl Into<RefetchOn>) -> Self {
        self.refetch_on_window_focus = Some(value.into());
        self
    }

    /// Whether to refetch when the network reconnects.
    pub fn refetch_on_reconnect(mut self, value: impl Into<RefetchOn>) -> Self {
        self.refetch_on_reconnect = Some(value.into());
        self
    }

    /// Refetch on this interval while subscribed.
    pub fn refetch_interval(mut self, interval: Duration) -> Self {
        self.refetch_interval = Some(interval);
        self
    }

    /// Keep the interval running while the window is unfocused. Default: `false`.
    pub fn refetch_interval_in_background(mut self, value: bool) -> Self {
        self.refetch_interval_in_background = value;
        self
    }

    /// Whether fetches wait for the network.
    pub fn network_mode(mut self, mode: NetworkMode) -> Self {
        self.network_mode = Some(mode);
        self
    }
}

impl<T, E, S> QueryOptions<T, E, S>
where
    T: PartialEq + Send + Sync + 'static,
    E: Send + Sync + 'static,
    S: Send + Sync + 'static,
{
    /// TanStack's `structuralSharing`: keep the old data when new data is
    /// equal, so pointer checks and `select` memoization see no change.
    pub fn structural_sharing(mut self) -> Self {
        self.structural_sharing = Some(Arc::new(|a: &T, b: &T| a == b));
        self
    }
}

impl<T> From<T> for PlaceholderData<T> {
    fn from(value: T) -> Self {
        Self::Value(Arc::new(value))
    }
}

impl<T, E, S> Clone for QueryOptions<T, E, S> {
    fn clone(&self) -> Self {
        Self {
            query_key: self.query_key.clone(),
            query_fn: self.query_fn.clone(),
            enabled: self.enabled,
            stale_time: self.stale_time,
            gc_time: self.gc_time,
            retry: self.retry.clone(),
            retry_delay: self.retry_delay.clone(),
            retry_on_mount: self.retry_on_mount,
            select: self.select.clone(),
            identity: self.identity,
            placeholder_data: self.placeholder_data.clone(),
            initial_data: self.initial_data.clone(),
            initial_data_updated_at: self.initial_data_updated_at,
            refetch_on_mount: self.refetch_on_mount,
            refetch_on_window_focus: self.refetch_on_window_focus,
            refetch_on_reconnect: self.refetch_on_reconnect,
            refetch_interval: self.refetch_interval,
            refetch_interval_in_background: self.refetch_interval_in_background,
            network_mode: self.network_mode,
            structural_sharing: self.structural_sharing.clone(),
        }
    }
}
