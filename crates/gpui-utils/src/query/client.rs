//! [`QueryClient`], TanStack's `QueryClient`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use futures::FutureExt as _;
use parking_lot::Mutex;
use swr_core::{Runtime, SwrClient};

use super::cache::{InvalidateQueryFilters, QueryCache, QueryFilters, QueryTypeFilter, RefetchType};
use super::key::QueryKey;
use super::mutation::MutationCache;
use super::options::QueryOptions;
use super::query::{FetchResult, Query};
use super::types::{BoxFuture, CancelOptions, DefaultOptions, FetchStatus, QueryState, Retry};

pub(crate) struct ClientShared {
    pub runtime: Arc<dyn Runtime>,
    pub cache: QueryCache,
    pub mutations: MutationCache,
    pub swr: SwrClient,
    defaults: Mutex<DefaultOptions>,
    focused: AtomicBool,
    online: AtomicBool,
    ids: AtomicU64,
}

impl ClientShared {
    pub fn defaults(&self) -> DefaultOptions {
        self.defaults.lock().clone()
    }

    pub fn is_focused(&self) -> bool {
        self.focused.load(Ordering::SeqCst)
    }

    pub fn is_online(&self) -> bool {
        self.online.load(Ordering::SeqCst)
    }

    pub fn next_id(&self) -> u64 {
        self.ids.fetch_add(1, Ordering::SeqCst)
    }
}

/// Options for refetches started by the client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefetchOptions {
    /// Replace a running fetch instead of joining it. Default: `true`.
    pub cancel_refetch: bool,
}

impl Default for RefetchOptions {
    fn default() -> Self {
        Self { cancel_refetch: true }
    }
}

/// The query client: the cache plus the methods that read and change it.
///
/// Cheap to clone; clones share one cache.
#[derive(Clone)]
pub struct QueryClient {
    pub(crate) shared: Arc<ClientShared>,
}

impl QueryClient {
    /// A client on `runtime`, with TanStack's defaults.
    pub fn new(runtime: Arc<dyn Runtime>) -> Self {
        Self::with_defaults(runtime, DefaultOptions::default())
    }

    /// A client with its own defaults.
    pub fn with_defaults(runtime: Arc<dyn Runtime>, defaults: DefaultOptions) -> Self {
        let swr = SwrClient::new(runtime.clone());
        Self {
            shared: Arc::new(ClientShared {
                runtime,
                cache: QueryCache::default(),
                mutations: MutationCache::default(),
                swr,
                defaults: Mutex::new(defaults),
                focused: AtomicBool::new(true),
                online: AtomicBool::new(true),
                ids: AtomicU64::new(1),
            }),
        }
    }

    /// The runtime the client schedules fetches and timers on.
    pub fn runtime(&self) -> &Arc<dyn Runtime> {
        &self.shared.runtime
    }

    /// The swr client that carries observer results to GPUI.
    pub fn swr(&self) -> &SwrClient {
        &self.shared.swr
    }

    /// The query cache.
    pub fn get_query_cache(&self) -> &QueryCache {
        &self.shared.cache
    }

    /// The mutation cache.
    pub fn get_mutation_cache(&self) -> &MutationCache {
        &self.shared.mutations
    }

    /// The current defaults.
    pub fn get_default_options(&self) -> DefaultOptions {
        self.shared.defaults()
    }

    /// Replace the defaults.
    pub fn set_default_options(&self, defaults: DefaultOptions) {
        *self.shared.defaults.lock() = defaults;
    }

    /// Whether the app counts as focused.
    pub fn is_focused(&self) -> bool {
        self.shared.is_focused()
    }

    /// TanStack's `focusManager.setFocused`. Regaining focus refetches stale
    /// queries and resumes paused fetches.
    pub fn set_focused(&self, focused: bool) {
        let was = self.shared.focused.swap(focused, Ordering::SeqCst);
        if focused && !was {
            self.shared.cache.on_focus();
        }
    }

    /// Whether the app counts as online.
    pub fn is_online(&self) -> bool {
        self.shared.is_online()
    }

    /// TanStack's `onlineManager.setOnline`. Reconnecting refetches stale
    /// queries and resumes paused fetches and mutations.
    pub fn set_online(&self, online: bool) {
        let was = self.shared.online.swap(online, Ordering::SeqCst);
        if online && !was {
            self.shared.cache.on_online();
            self.shared.mutations.on_online();
        }
    }

    pub(crate) fn build<T, E, S>(&self, options: &QueryOptions<T, E, S>) -> Arc<Query<T, E>>
    where
        T: Send + Sync + 'static,
        E: Send + Sync + 'static,
    {
        self.shared.cache.build(&self.shared, options)
    }

    /// The cached data for a key.
    pub fn get_query_data<T, E>(&self, key: &QueryKey<T, E>) -> Option<Arc<T>>
    where
        T: Send + Sync + 'static,
        E: Send + Sync + 'static,
    {
        self.shared.cache.get(key)?.state().data
    }

    /// The cached state for a key.
    pub fn get_query_state<T, E>(&self, key: &QueryKey<T, E>) -> Option<QueryState<T, E>>
    where
        T: Send + Sync + 'static,
        E: Send + Sync + 'static,
    {
        Some(self.shared.cache.get(key)?.state())
    }

    /// Set the data for a key, creating the query if needed.
    pub fn set_query_data<T, E>(&self, key: &QueryKey<T, E>, data: T) -> Arc<T>
    where
        T: Send + Sync + 'static,
        E: Send + Sync + 'static,
    {
        let query = self.build(&QueryOptions::key(key.clone()));
        query.set_data(data, None)
    }

    /// Update the data for a key from its current data. Returning `None` changes
    /// nothing and creates no query.
    pub fn set_query_data_with<T, E>(&self, key: &QueryKey<T, E>, updater: impl FnOnce(Option<&Arc<T>>) -> Option<T>) -> Option<Arc<T>>
    where
        T: Send + Sync + 'static,
        E: Send + Sync + 'static,
    {
        let previous = self.get_query_data(key);
        let data = updater(previous.as_ref())?;
        Some(self.set_query_data(key, data))
    }

    /// The number of queries fetching.
    pub fn is_fetching(&self, filters: impl Into<QueryFilters>) -> usize {
        let filters = filters.into().fetch_status(FetchStatus::Fetching);
        self.shared.cache.find_erased(&filters).len()
    }

    /// The number of mutations running.
    pub fn is_mutating(&self) -> usize {
        self.shared.mutations.pending_count()
    }

    /// Fetch a query, or return its cached data if fresh. Retries default to none.
    pub fn fetch_query<T, E>(&self, options: QueryOptions<T, E>) -> BoxFuture<FetchResult<T, E>>
    where
        T: Send + Sync + 'static,
        E: Send + Sync + 'static,
    {
        let mut options = options;
        if options.retry.is_none() {
            options.retry = Some(Retry::Count(0));
        }
        let stale_time = options.stale_time.unwrap_or(self.shared.defaults().queries.stale_time);
        let query = self.build(&options);
        if query.is_stale_by_time(stale_time) {
            query.set_options(&options);
            query.fetch(false)
        } else {
            let data = query.state().data.expect("fresh queries have data");
            Box::pin(futures::future::ready(Ok(data)))
        }
    }

    /// Fetch a query into the cache, ignoring the result.
    pub fn prefetch_query<T, E>(&self, options: QueryOptions<T, E>) -> BoxFuture<()>
    where
        T: Send + Sync + 'static,
        E: Send + Sync + 'static,
    {
        Box::pin(self.fetch_query(options).map(|_| ()))
    }

    /// Return cached data, or fetch it if there is none.
    pub fn ensure_query_data<T, E>(&self, options: QueryOptions<T, E>) -> BoxFuture<FetchResult<T, E>>
    where
        T: Send + Sync + 'static,
        E: Send + Sync + 'static,
    {
        self.ensure_query_data_with(options, false)
    }

    /// [`ensure_query_data`](Self::ensure_query_data), also prefetching stale
    /// data in the background when `revalidate_if_stale` is set.
    pub fn ensure_query_data_with<T, E>(&self, options: QueryOptions<T, E>, revalidate_if_stale: bool) -> BoxFuture<FetchResult<T, E>>
    where
        T: Send + Sync + 'static,
        E: Send + Sync + 'static,
    {
        let query = self.build(&options);
        let Some(data) = query.state().data else {
            return self.fetch_query(options);
        };
        let stale_time = options.stale_time.unwrap_or(self.shared.defaults().queries.stale_time);
        if revalidate_if_stale && query.is_stale_by_time(stale_time) {
            drop(self.prefetch_query(options));
        }
        Box::pin(futures::future::ready(Ok(data)))
    }

    /// Mark matching queries stale and refetch the active ones.
    pub fn invalidate_queries(&self, filters: impl Into<InvalidateQueryFilters>) -> BoxFuture<()> {
        self.invalidate_queries_with(filters, RefetchOptions::default())
    }

    /// [`invalidate_queries`](Self::invalidate_queries) with refetch options.
    pub fn invalidate_queries_with(&self, filters: impl Into<InvalidateQueryFilters>, options: RefetchOptions) -> BoxFuture<()> {
        let InvalidateQueryFilters { filters, refetch_type } = filters.into();
        for query in self.shared.cache.find_erased(&filters) {
            query.invalidate_erased();
        }
        let query_type = match refetch_type {
            Some(RefetchType::None) => return Box::pin(futures::future::ready(())),
            Some(RefetchType::Active) => QueryTypeFilter::Active,
            Some(RefetchType::Inactive) => QueryTypeFilter::Inactive,
            Some(RefetchType::All) => QueryTypeFilter::All,
            None if filters.query_type != QueryTypeFilter::All => filters.query_type,
            None => QueryTypeFilter::Active,
        };
        self.refetch_queries_with(filters.query_type(query_type), options)
    }

    /// Refetch matching queries that aren't disabled.
    pub fn refetch_queries(&self, filters: impl Into<QueryFilters>) -> BoxFuture<()> {
        self.refetch_queries_with(filters, RefetchOptions::default())
    }

    /// [`refetch_queries`](Self::refetch_queries) with refetch options.
    pub fn refetch_queries_with(&self, filters: impl Into<QueryFilters>, options: RefetchOptions) -> BoxFuture<()> {
        let fetches: Vec<_> = self
            .shared
            .cache
            .find_erased(&filters.into())
            .into_iter()
            .filter(|query| !query.is_disabled())
            .map(|query| query.refetch_erased(options.cancel_refetch))
            .collect();
        Box::pin(futures::future::join_all(fetches).map(|_| ()))
    }

    /// Cancel matching fetches, reverting their state.
    pub fn cancel_queries(&self, filters: impl Into<QueryFilters>) -> BoxFuture<()> {
        self.cancel_queries_with(filters, CancelOptions::default())
    }

    /// [`cancel_queries`](Self::cancel_queries) with cancel options.
    pub fn cancel_queries_with(&self, filters: impl Into<QueryFilters>, options: CancelOptions) -> BoxFuture<()> {
        for query in self.shared.cache.find_erased(&filters.into()) {
            query.cancel_erased(options);
        }
        Box::pin(futures::future::ready(()))
    }

    /// Remove matching queries from the cache.
    pub fn remove_queries(&self, filters: impl Into<QueryFilters>) {
        for query in self.shared.cache.find_erased(&filters.into()) {
            self.shared.cache.remove(&query);
        }
    }

    /// Reset matching queries to their initial state and refetch the active ones.
    pub fn reset_queries(&self, filters: impl Into<QueryFilters>) -> BoxFuture<()> {
        let filters = filters.into();
        for query in self.shared.cache.find_erased(&filters) {
            query.reset_erased();
        }
        let query_type = if filters.query_type == QueryTypeFilter::All { QueryTypeFilter::Active } else { filters.query_type };
        self.refetch_queries(filters.query_type(query_type))
    }

    /// Remove every query and mutation.
    pub fn clear(&self) {
        self.shared.cache.clear();
        self.shared.mutations.clear();
    }
}

impl gpui::Global for QueryClient {}

#[cfg(test)]
#[path = "client.test.rs"]
mod tests;
