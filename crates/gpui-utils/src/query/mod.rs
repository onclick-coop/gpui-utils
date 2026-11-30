//! TanStack Query v5 for GPUI, on swr-core and swr-gpui-pre.
//!
//! The names follow `@tanstack/query-core` and `@tanstack/vue-query` in snake case.
//! See `README.md` in this directory for an example and the differences.

mod cache;
mod client;
mod gpui;
mod key;
mod mutation;
mod observer;
mod options;
#[allow(clippy::module_inception)]
mod query;
mod retryer;
#[cfg(test)]
mod test_util;
mod types;

pub use cache::{InvalidateQueryFilters, QueryCache, QueryFilters, QueryPredicate, QueryTypeFilter, RefetchType};
pub use client::{QueryClient, RefetchOptions};
pub use gpui::{UseMutation, UseQuery, focus_manager, provide_query_client, use_mutation, use_query, use_query_client};
pub use key::{IntoSegment, Key, QueryKey, Segment};
pub use mutation::{
    Mutation, MutationCache, MutationError, MutationFunctionContext, MutationObserver, MutationObserverResult, MutationOptions,
    MutationState, MutationStatus,
};
pub use observer::{QueryObserver, QueryObserverResult, QuerySubscription};
pub use options::QueryOptions;
pub use query::{CachedQuery, Query};
pub use swr_core::{Instant, Runtime};
pub use swr_gpui_pre::GpuiRuntime;
pub use types::{
    AbortSignal, BoxFuture, CancelOptions, CancelledError, DefaultOptions, FetchStatus, GC_NEVER, InitialData, MutationDefaults,
    NetworkMode, PlaceholderData, QueryDefaults, QueryError, QueryFn, QueryFunctionContext, QueryState, QueryStatus, RefetchOn, Retry,
    RetryDelay, RetryDelayFn, RetryFn, STALE_NEVER, default_retry_delay,
};

#[cfg(test)]
#[path = "mod.upstream.test.rs"]
mod upstream_tests;
