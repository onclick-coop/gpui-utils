//! Shared state, option, and error types.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use swr_core::Instant;

use super::key::QueryKey;

/// A boxed, sendable future.
pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send + 'static>>;

/// TanStack's `status`: whether the query has data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QueryStatus {
    /// No data yet.
    Pending,
    /// The last fetch failed.
    Error,
    /// Data is available.
    Success,
}

/// TanStack's `fetchStatus`: whether the query function is running.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FetchStatus {
    /// The query function is running.
    Fetching,
    /// A fetch wants to run but is waiting for the network or focus.
    Paused,
    /// Nothing is running.
    Idle,
}

/// The state of one cached query, TanStack's `QueryState`.
pub struct QueryState<T, E> {
    /// The last successful data.
    pub data: Option<Arc<T>>,
    /// How many times data was set.
    pub data_update_count: u32,
    /// When data was last set.
    pub data_updated_at: Option<Instant>,
    /// The last error.
    pub error: Option<Arc<E>>,
    /// How many times an error was set.
    pub error_update_count: u32,
    /// When the error was last set.
    pub error_updated_at: Option<Instant>,
    /// Failures in the current fetch, counting retries.
    pub fetch_failure_count: u32,
    /// The last failure in the current fetch.
    pub fetch_failure_reason: Option<Arc<E>>,
    /// Whether the query was invalidated since its last data.
    pub is_invalidated: bool,
    /// Pending, error, or success.
    pub status: QueryStatus,
    /// Fetching, paused, or idle.
    pub fetch_status: FetchStatus,
}

impl<T, E> QueryState<T, E> {
    pub(crate) fn new(data: Option<Arc<T>>, updated_at: Option<Instant>) -> Self {
        let has_data = data.is_some();
        Self {
            data,
            data_update_count: 0,
            data_updated_at: if has_data { updated_at } else { None },
            error: None,
            error_update_count: 0,
            error_updated_at: None,
            fetch_failure_count: 0,
            fetch_failure_reason: None,
            is_invalidated: false,
            status: if has_data { QueryStatus::Success } else { QueryStatus::Pending },
            fetch_status: FetchStatus::Idle,
        }
    }
}

impl<T, E> Clone for QueryState<T, E> {
    fn clone(&self) -> Self {
        Self {
            data: self.data.clone(),
            data_update_count: self.data_update_count,
            data_updated_at: self.data_updated_at,
            error: self.error.clone(),
            error_update_count: self.error_update_count,
            error_updated_at: self.error_updated_at,
            fetch_failure_count: self.fetch_failure_count,
            fetch_failure_reason: self.fetch_failure_reason.clone(),
            is_invalidated: self.is_invalidated,
            status: self.status,
            fetch_status: self.fetch_status,
        }
    }
}

impl<T, E> fmt::Debug for QueryState<T, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QueryState")
            .field("has_data", &self.data.is_some())
            .field("data_update_count", &self.data_update_count)
            .field("has_error", &self.error.is_some())
            .field("error_update_count", &self.error_update_count)
            .field("fetch_failure_count", &self.fetch_failure_count)
            .field("is_invalidated", &self.is_invalidated)
            .field("status", &self.status)
            .field("fetch_status", &self.fetch_status)
            .finish()
    }
}

/// TanStack's `CancelledError`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct CancelledError {
    /// The query state was reverted to before the fetch.
    pub revert: bool,
    /// The cancel came from a refetch that replaced this fetch.
    pub silent: bool,
}

/// Options for `cancel_queries` and `Query::cancel`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CancelOptions {
    /// Revert the state to before the fetch. Default: `true` for `cancel_queries`.
    pub revert: bool,
    /// Don't report the cancel. Default: `false`.
    pub silent: bool,
}

impl Default for CancelOptions {
    fn default() -> Self {
        Self { revert: true, silent: false }
    }
}

/// Why a fetch did not produce data.
pub enum QueryError<E> {
    /// The query function failed, after any retries.
    Failed(Arc<E>),
    /// The fetch was cancelled.
    Cancelled(CancelledError),
    /// The query has no query function.
    MissingQueryFn,
}

impl<E> QueryError<E> {
    /// The query function's error, if that is why it failed.
    pub fn error(&self) -> Option<&Arc<E>> {
        match self {
            Self::Failed(error) => Some(error),
            _ => None,
        }
    }

    /// Whether the fetch was cancelled.
    pub fn is_cancelled(&self) -> bool {
        matches!(self, Self::Cancelled(_))
    }
}

impl<E> Clone for QueryError<E> {
    fn clone(&self) -> Self {
        match self {
            Self::Failed(error) => Self::Failed(error.clone()),
            Self::Cancelled(cancelled) => Self::Cancelled(*cancelled),
            Self::MissingQueryFn => Self::MissingQueryFn,
        }
    }
}

impl<E: fmt::Debug> fmt::Debug for QueryError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(error) => f.debug_tuple("Failed").field(error).finish(),
            Self::Cancelled(cancelled) => f.debug_tuple("Cancelled").field(cancelled).finish(),
            Self::MissingQueryFn => f.write_str("MissingQueryFn"),
        }
    }
}

impl<E: fmt::Display> fmt::Display for QueryError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(error) => error.fmt(f),
            Self::Cancelled(_) => f.write_str("CancelledError"),
            Self::MissingQueryFn => f.write_str("Missing queryFn"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for QueryError<E> {}

/// Decides a retry from the failure count so far and the error.
pub type RetryFn<E> = Arc<dyn Fn(u32, &E) -> bool + Send + Sync>;

/// Picks a retry delay from the failure count so far and the error.
pub type RetryDelayFn<E> = Arc<dyn Fn(u32, &E) -> Duration + Send + Sync>;

/// Picks placeholder data from the previous query's data.
pub type PlaceholderFn<T> = Arc<dyn Fn(Option<&Arc<T>>) -> Option<Arc<T>> + Send + Sync>;

/// TanStack's `retry`: whether to retry a failed function.
pub enum Retry<E> {
    /// Retry up to this many times.
    Count(u32),
    /// Retry forever.
    Always,
    /// Decide from the failure count so far and the error.
    Fn(RetryFn<E>),
}

impl<E> Retry<E> {
    /// Decide from a function of the failure count and the error.
    pub fn when(f: impl Fn(u32, &E) -> bool + Send + Sync + 'static) -> Self {
        Self::Fn(Arc::new(f))
    }

    pub(crate) fn should_retry(&self, failure_count: u32, error: &E) -> bool {
        match self {
            Self::Count(count) => failure_count < *count,
            Self::Always => true,
            Self::Fn(f) => f(failure_count, error),
        }
    }
}

impl<E> Clone for Retry<E> {
    fn clone(&self) -> Self {
        match self {
            Self::Count(count) => Self::Count(*count),
            Self::Always => Self::Always,
            Self::Fn(f) => Self::Fn(f.clone()),
        }
    }
}

impl<E> From<bool> for Retry<E> {
    fn from(retry: bool) -> Self {
        if retry { Self::Always } else { Self::Count(0) }
    }
}

impl<E> From<u32> for Retry<E> {
    fn from(count: u32) -> Self {
        Self::Count(count)
    }
}

/// TanStack's `retryDelay`.
pub enum RetryDelay<E> {
    /// The same delay before every retry.
    Fixed(Duration),
    /// A delay from the failure count so far and the error.
    Fn(RetryDelayFn<E>),
}

impl<E> RetryDelay<E> {
    /// A delay from a function of the failure count and the error.
    pub fn with(f: impl Fn(u32, &E) -> Duration + Send + Sync + 'static) -> Self {
        Self::Fn(Arc::new(f))
    }

    pub(crate) fn delay(&self, failure_count: u32, error: &E) -> Duration {
        match self {
            Self::Fixed(delay) => *delay,
            Self::Fn(f) => f(failure_count, error),
        }
    }
}

impl<E> Clone for RetryDelay<E> {
    fn clone(&self) -> Self {
        match self {
            Self::Fixed(delay) => Self::Fixed(*delay),
            Self::Fn(f) => Self::Fn(f.clone()),
        }
    }
}

impl<E> From<Duration> for RetryDelay<E> {
    fn from(delay: Duration) -> Self {
        Self::Fixed(delay)
    }
}

/// TanStack's default delay: 1s doubling per failure, capped at 30s.
pub fn default_retry_delay(failure_count: u32) -> Duration {
    let ms = 1000u64.saturating_mul(1u64 << failure_count.min(16));
    Duration::from_millis(ms.min(30_000))
}

/// TanStack's `refetchOnMount`, `refetchOnWindowFocus`, and `refetchOnReconnect`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefetchOn {
    /// Refetch when the data is stale.
    IfStale,
    /// Always refetch.
    Always,
    /// Never refetch.
    Never,
}

impl From<bool> for RefetchOn {
    fn from(value: bool) -> Self {
        if value { Self::IfStale } else { Self::Never }
    }
}

/// TanStack's `networkMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NetworkMode {
    /// Fetch only while online; pause otherwise. The default.
    #[default]
    Online,
    /// Fetch regardless of the network.
    Always,
}

/// The stale time meaning TanStack's `Infinity`.
pub const STALE_NEVER: Duration = Duration::MAX;

/// The gc time meaning TanStack's `Infinity`.
pub const GC_NEVER: Duration = Duration::MAX;

/// Client-wide query defaults, TanStack's `defaultOptions.queries`.
#[derive(Clone, Debug)]
pub struct QueryDefaults {
    /// Default: zero, so data is stale at once.
    pub stale_time: Duration,
    /// Default: 5 minutes.
    pub gc_time: Duration,
    /// Retries for failed queries. Default: 3.
    pub retry: u32,
    /// `None` uses [`default_retry_delay`].
    pub retry_delay: Option<Duration>,
    /// Default: refetch stale queries on mount.
    pub refetch_on_mount: RefetchOn,
    /// Default: refetch stale queries on focus.
    pub refetch_on_window_focus: RefetchOn,
    /// Default: refetch stale queries on reconnect.
    pub refetch_on_reconnect: RefetchOn,
    /// Default: online.
    pub network_mode: NetworkMode,
}

impl Default for QueryDefaults {
    fn default() -> Self {
        Self {
            stale_time: Duration::ZERO,
            gc_time: Duration::from_secs(300),
            retry: 3,
            retry_delay: None,
            refetch_on_mount: RefetchOn::IfStale,
            refetch_on_window_focus: RefetchOn::IfStale,
            refetch_on_reconnect: RefetchOn::IfStale,
            network_mode: NetworkMode::Online,
        }
    }
}

/// Client-wide mutation defaults, TanStack's `defaultOptions.mutations`.
#[derive(Clone, Debug)]
pub struct MutationDefaults {
    /// Retries for failed mutations. Default: 0.
    pub retry: u32,
    /// `None` uses [`default_retry_delay`].
    pub retry_delay: Option<Duration>,
    /// Default: 5 minutes.
    pub gc_time: Duration,
    /// Default: online.
    pub network_mode: NetworkMode,
}

impl Default for MutationDefaults {
    fn default() -> Self {
        Self { retry: 0, retry_delay: None, gc_time: Duration::from_secs(300), network_mode: NetworkMode::Online }
    }
}

/// TanStack's `defaultOptions`.
#[derive(Clone, Debug, Default)]
pub struct DefaultOptions {
    /// Query defaults.
    pub queries: QueryDefaults,
    /// Mutation defaults.
    pub mutations: MutationDefaults,
}

/// TanStack's `AbortSignal`, passed to query functions.
#[derive(Clone, Debug, Default)]
pub struct AbortSignal(Arc<AtomicBool>);

impl AbortSignal {
    /// Whether the fetch was aborted.
    pub fn aborted(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    pub(crate) fn abort(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// What a query function receives, TanStack's `QueryFunctionContext`.
pub struct QueryFunctionContext<T, E> {
    /// The query's key.
    pub query_key: QueryKey<T, E>,
    signal: AbortSignal,
    consumed: Arc<AtomicBool>,
}

impl<T, E> QueryFunctionContext<T, E> {
    pub(crate) fn new(query_key: QueryKey<T, E>, signal: AbortSignal, consumed: Arc<AtomicBool>) -> Self {
        Self { query_key, signal, consumed }
    }

    /// The abort signal. Reading it tells the query that the function supports
    /// cancellation, so it is cancelled when its last observer unsubscribes.
    pub fn signal(&self) -> AbortSignal {
        self.consumed.store(true, Ordering::SeqCst);
        self.signal.clone()
    }
}

/// A query function.
pub type QueryFn<T, E> = Arc<dyn Fn(QueryFunctionContext<T, E>) -> BoxFuture<Result<T, E>> + Send + Sync>;

/// TanStack's `placeholderData`.
pub enum PlaceholderData<T> {
    /// A fixed placeholder.
    Value(Arc<T>),
    /// A placeholder from the previous query's data, as with `keepPreviousData`.
    Fn(PlaceholderFn<T>),
}

impl<T> PlaceholderData<T> {
    /// A placeholder from a function of the previous data.
    pub fn with(f: impl Fn(Option<&Arc<T>>) -> Option<Arc<T>> + Send + Sync + 'static) -> Self {
        Self::Fn(Arc::new(f))
    }

    /// TanStack's `keepPreviousData`: show the previous query's data.
    pub fn keep_previous_data() -> Self {
        Self::with(|previous| previous.cloned())
    }
}

impl<T> Clone for PlaceholderData<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Value(value) => Self::Value(value.clone()),
            Self::Fn(f) => Self::Fn(f.clone()),
        }
    }
}

/// TanStack's `initialData`.
pub enum InitialData<T> {
    /// A fixed value.
    Value(Arc<T>),
    /// A function called when the query is created.
    Fn(Arc<dyn Fn() -> Option<T> + Send + Sync>),
}

impl<T> InitialData<T> {
    pub(crate) fn resolve(&self) -> Option<Arc<T>> {
        match self {
            Self::Value(value) => Some(value.clone()),
            Self::Fn(f) => f().map(Arc::new),
        }
    }
}

impl<T> Clone for InitialData<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Value(value) => Self::Value(value.clone()),
            Self::Fn(f) => Self::Fn(f.clone()),
        }
    }
}

pub(crate) fn add_duration(at: Instant, duration: Duration) -> Option<Instant> {
    at.checked_add(duration)
}
