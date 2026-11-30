//! Mutations: [`Mutation`], [`MutationObserver`], and the mutation cache.

use std::fmt;
use std::future::Future;
use std::sync::{Arc, Weak};
use std::time::Duration;

use futures::FutureExt as _;
use futures::channel::oneshot;
use parking_lot::Mutex;
use swr_core::Instant;

use super::client::{ClientShared, QueryClient};
use super::key::Key;
use super::observer::QuerySubscription;
use super::retryer::{self, RetryConfig, RetryControl, RetryHooks, RetryOutcome};
use super::types::{BoxFuture, NetworkMode, Retry, RetryDelay, add_duration};

/// TanStack's mutation `status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MutationStatus {
    /// Not run yet, or reset.
    Idle,
    /// Running.
    Pending,
    /// The last run succeeded.
    Success,
    /// The last run failed.
    Error,
}

/// Why a mutation did not produce data.
pub enum MutationError<E> {
    /// The mutation function failed, after any retries.
    Failed(Arc<E>),
    /// The options have no mutation function.
    MissingMutationFn,
}

impl<E> MutationError<E> {
    /// The mutation function's error, if that is why it failed.
    pub fn error(&self) -> Option<&Arc<E>> {
        match self {
            Self::Failed(error) => Some(error),
            Self::MissingMutationFn => None,
        }
    }
}

impl<E> Clone for MutationError<E> {
    fn clone(&self) -> Self {
        match self {
            Self::Failed(error) => Self::Failed(error.clone()),
            Self::MissingMutationFn => Self::MissingMutationFn,
        }
    }
}

impl<E: fmt::Debug> fmt::Debug for MutationError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(error) => f.debug_tuple("Failed").field(error).finish(),
            Self::MissingMutationFn => f.write_str("MissingMutationFn"),
        }
    }
}

impl<E: fmt::Display> fmt::Display for MutationError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(error) => error.fmt(f),
            Self::MissingMutationFn => f.write_str("No mutationFn found"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for MutationError<E> {}

/// What mutation functions and callbacks receive, TanStack's `MutationFunctionContext`.
#[derive(Clone)]
pub struct MutationFunctionContext {
    /// The client running the mutation.
    pub client: QueryClient,
    /// The mutation's key.
    pub mutation_key: Option<Key>,
}

type MutationFn<V, D, E> = Arc<dyn Fn(V, &MutationFunctionContext) -> BoxFuture<Result<D, E>> + Send + Sync>;
type OnMutate<V, C> = Arc<dyn Fn(&V, &MutationFunctionContext) -> C + Send + Sync>;
type OnSuccess<V, D, C> = Arc<dyn Fn(&D, &V, Option<&C>, &MutationFunctionContext) + Send + Sync>;
type OnError<V, E, C> = Arc<dyn Fn(&E, &V, Option<&C>, &MutationFunctionContext) + Send + Sync>;
type OnSettled<V, D, E, C> = Arc<dyn Fn(Option<&D>, Option<&E>, &V, Option<&C>, &MutationFunctionContext) + Send + Sync>;

/// Options for a mutation. `V` is the variables, `D` the data, `E` the error,
/// and `C` what `on_mutate` returns.
pub struct MutationOptions<V, D, E, C = ()> {
    mutation_fn: Option<MutationFn<V, D, E>>,
    mutation_key: Option<Key>,
    on_mutate: Option<OnMutate<V, C>>,
    on_success: Option<OnSuccess<V, D, C>>,
    on_error: Option<OnError<V, E, C>>,
    on_settled: Option<OnSettled<V, D, E, C>>,
    retry: Option<Retry<E>>,
    retry_delay: Option<RetryDelay<E>>,
    gc_time: Option<Duration>,
    network_mode: Option<NetworkMode>,
}

impl<V, D, E, C> Clone for MutationOptions<V, D, E, C> {
    fn clone(&self) -> Self {
        Self {
            mutation_fn: self.mutation_fn.clone(),
            mutation_key: self.mutation_key.clone(),
            on_mutate: self.on_mutate.clone(),
            on_success: self.on_success.clone(),
            on_error: self.on_error.clone(),
            on_settled: self.on_settled.clone(),
            retry: self.retry.clone(),
            retry_delay: self.retry_delay.clone(),
            gc_time: self.gc_time,
            network_mode: self.network_mode,
        }
    }
}

impl<V, D, E> MutationOptions<V, D, E, ()>
where
    V: Clone + Send + Sync + 'static,
    D: Send + Sync + 'static,
    E: Send + Sync + 'static,
{
    /// Options with a mutation function.
    pub fn new<F, Fut>(mutation_fn: F) -> Self
    where
        F: Fn(V, &MutationFunctionContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<D, E>> + Send + 'static,
    {
        let mut options = Self::empty();
        options.mutation_fn = Some(Arc::new(move |variables, cx| Box::pin(mutation_fn(variables, cx))));
        options
    }

    /// Options with no mutation function.
    pub fn empty() -> Self {
        Self {
            mutation_fn: None,
            mutation_key: None,
            on_mutate: None,
            on_success: None,
            on_error: None,
            on_settled: None,
            retry: None,
            retry_delay: None,
            gc_time: None,
            network_mode: None,
        }
    }

    /// Run before the mutation function. Its result reaches the other callbacks.
    ///
    /// Call it before `on_success`, `on_error`, and `on_settled`, since it sets their context type.
    pub fn on_mutate<C2>(
        self,
        on_mutate: impl Fn(&V, &MutationFunctionContext) -> C2 + Send + Sync + 'static,
    ) -> MutationOptions<V, D, E, C2> {
        MutationOptions {
            mutation_fn: self.mutation_fn,
            mutation_key: self.mutation_key,
            on_mutate: Some(Arc::new(on_mutate)),
            on_success: None,
            on_error: None,
            on_settled: None,
            retry: self.retry,
            retry_delay: self.retry_delay,
            gc_time: self.gc_time,
            network_mode: self.network_mode,
        }
    }
}

impl<V, D, E, C> MutationOptions<V, D, E, C>
where
    V: Clone + Send + Sync + 'static,
    D: Send + Sync + 'static,
    E: Send + Sync + 'static,
    C: Send + Sync + 'static,
{
    /// A key for filtering mutations.
    pub fn mutation_key(mut self, key: impl Into<Key>) -> Self {
        self.mutation_key = Some(key.into());
        self
    }

    /// Run after success.
    pub fn on_success(mut self, f: impl Fn(&D, &V, Option<&C>, &MutationFunctionContext) + Send + Sync + 'static) -> Self {
        self.on_success = Some(Arc::new(f));
        self
    }

    /// Run after failure.
    pub fn on_error(mut self, f: impl Fn(&E, &V, Option<&C>, &MutationFunctionContext) + Send + Sync + 'static) -> Self {
        self.on_error = Some(Arc::new(f));
        self
    }

    /// Run after success or failure.
    pub fn on_settled(
        mut self,
        f: impl Fn(Option<&D>, Option<&E>, &V, Option<&C>, &MutationFunctionContext) + Send + Sync + 'static,
    ) -> Self {
        self.on_settled = Some(Arc::new(f));
        self
    }

    /// Retries for a failed run. Default: none.
    pub fn retry(mut self, retry: impl Into<Retry<E>>) -> Self {
        self.retry = Some(retry.into());
        self
    }

    /// The delay before each retry.
    pub fn retry_delay(mut self, retry_delay: impl Into<RetryDelay<E>>) -> Self {
        self.retry_delay = Some(retry_delay.into());
        self
    }

    /// How long a finished, unobserved mutation stays cached.
    pub fn gc_time(mut self, gc_time: Duration) -> Self {
        self.gc_time = Some(gc_time);
        self
    }

    /// Whether runs wait for the network.
    pub fn network_mode(mut self, mode: NetworkMode) -> Self {
        self.network_mode = Some(mode);
        self
    }
}

/// The state of one mutation, TanStack's `MutationState`.
pub struct MutationState<V, D, E, C> {
    /// What `on_mutate` returned.
    pub context: Option<Arc<C>>,
    /// The data from the last success.
    pub data: Option<Arc<D>>,
    /// The error from the last failure.
    pub error: Option<Arc<E>>,
    /// Failures in the current run.
    pub failure_count: u32,
    /// The last failure in the current run.
    pub failure_reason: Option<Arc<E>>,
    /// Waiting for the network.
    pub is_paused: bool,
    /// Idle, pending, success, or error.
    pub status: MutationStatus,
    /// The variables of the current run.
    pub variables: Option<Arc<V>>,
    /// When the current run started.
    pub submitted_at: Option<Instant>,
}

impl<V, D, E, C> MutationState<V, D, E, C> {
    fn idle() -> Self {
        Self {
            context: None,
            data: None,
            error: None,
            failure_count: 0,
            failure_reason: None,
            is_paused: false,
            status: MutationStatus::Idle,
            variables: None,
            submitted_at: None,
        }
    }
}

impl<V, D, E, C> Clone for MutationState<V, D, E, C> {
    fn clone(&self) -> Self {
        Self {
            context: self.context.clone(),
            data: self.data.clone(),
            error: self.error.clone(),
            failure_count: self.failure_count,
            failure_reason: self.failure_reason.clone(),
            is_paused: self.is_paused,
            status: self.status,
            variables: self.variables.clone(),
            submitted_at: self.submitted_at,
        }
    }
}

impl<V, D, E, C> fmt::Debug for MutationState<V, D, E, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MutationState")
            .field("status", &self.status)
            .field("has_data", &self.data.is_some())
            .field("has_error", &self.error.is_some())
            .field("failure_count", &self.failure_count)
            .field("is_paused", &self.is_paused)
            .finish()
    }
}

trait MutationLink: Send + Sync {
    fn id(&self) -> u64;
    fn on_mutation_update(&self);
}

struct MutationInner<V, D, E, C> {
    state: MutationState<V, D, E, C>,
    observers: Vec<Arc<dyn MutationLink>>,
    gc_generation: u64,
    control: Option<RetryControl>,
}

/// One run of a mutation, TanStack's `Mutation`.
pub struct Mutation<V, D, E, C> {
    id: u64,
    options: Mutex<MutationOptions<V, D, E, C>>,
    client: Weak<ClientShared>,
    me: Weak<Mutation<V, D, E, C>>,
    inner: Mutex<MutationInner<V, D, E, C>>,
}

impl<V, D, E, C> Mutation<V, D, E, C>
where
    V: Clone + Send + Sync + 'static,
    D: Send + Sync + 'static,
    E: Send + Sync + 'static,
    C: Send + Sync + 'static,
{
    fn new(client: &Arc<ClientShared>, options: MutationOptions<V, D, E, C>) -> Arc<Self> {
        let mutation = Arc::new_cyclic(|me| Self {
            id: client.next_id(),
            options: Mutex::new(options),
            client: Arc::downgrade(client),
            me: me.clone(),
            inner: Mutex::new(MutationInner { state: MutationState::idle(), observers: Vec::new(), gc_generation: 0, control: None }),
        });
        client.mutations.add(mutation.clone());
        mutation.schedule_gc();
        mutation
    }

    /// A copy of the current state.
    pub fn state(&self) -> MutationState<V, D, E, C> {
        self.inner.lock().state.clone()
    }

    /// The mutation's key.
    pub fn mutation_key(&self) -> Option<Key> {
        self.options.lock().mutation_key.clone()
    }

    /// Replace the options; callbacks of a running mutation see the new ones.
    pub fn set_options(&self, options: MutationOptions<V, D, E, C>) {
        *self.options.lock() = options;
    }

    fn update(&self, f: impl FnOnce(&mut MutationState<V, D, E, C>)) {
        let observers = {
            let mut inner = self.inner.lock();
            f(&mut inner.state);
            inner.observers.clone()
        };
        for observer in observers {
            observer.on_mutation_update();
        }
    }

    fn add_observer(&self, observer: Arc<dyn MutationLink>) {
        let mut inner = self.inner.lock();
        if inner.observers.iter().all(|o| o.id() != observer.id()) {
            inner.observers.push(observer);
            inner.gc_generation += 1;
        }
    }

    fn remove_observer(&self, id: u64) {
        let empty = {
            let mut inner = self.inner.lock();
            inner.observers.retain(|o| o.id() != id);
            inner.observers.is_empty()
        };
        if empty {
            self.schedule_gc();
        }
    }

    fn schedule_gc(&self) {
        let Some(client) = self.client.upgrade() else {
            return;
        };
        let generation = {
            let mut inner = self.inner.lock();
            inner.gc_generation += 1;
            inner.gc_generation
        };
        let gc_time = self.options.lock().gc_time.unwrap_or(client.defaults().mutations.gc_time);
        let runtime = client.runtime.clone();
        let Some(at) = add_duration(runtime.now(), gc_time) else {
            return;
        };
        let weak = self.me.clone();
        runtime.clone().spawn(Box::pin(async move {
            runtime.sleep_until(at).await;
            let Some(mutation) = weak.upgrade() else {
                return;
            };
            let (current, empty, pending) = {
                let inner = mutation.inner.lock();
                (inner.gc_generation == generation, inner.observers.is_empty(), inner.state.status == MutationStatus::Pending)
            };
            if current && empty {
                if pending {
                    mutation.schedule_gc();
                } else if let Some(client) = mutation.client.upgrade() {
                    client.mutations.remove(mutation.id);
                }
            }
        }));
    }

    /// Run the mutation. The run continues even if the future is dropped.
    pub fn execute(&self, variables: V) -> BoxFuture<Result<Arc<D>, MutationError<E>>> {
        let (Some(client), Some(me)) = (self.client.upgrade(), self.me.upgrade()) else {
            return Box::pin(futures::future::ready(Err(MutationError::MissingMutationFn)));
        };
        let options = self.options.lock().clone();
        let Some(mutation_fn) = options.mutation_fn.clone() else {
            return Box::pin(futures::future::ready(Err(MutationError::MissingMutationFn)));
        };
        let defaults = client.defaults().mutations;
        let network_mode = options.network_mode.unwrap_or(defaults.network_mode);
        let cx = MutationFunctionContext { client: QueryClient { shared: client.clone() }, mutation_key: options.mutation_key.clone() };
        let now = client.runtime.now();
        let is_paused = !retryer::can_fetch(&client, network_mode);
        let shared_vars = Arc::new(variables.clone());
        self.update(|state| {
            state.context = None;
            state.data = None;
            state.failure_count = 0;
            state.failure_reason = None;
            state.error = None;
            state.is_paused = is_paused;
            state.status = MutationStatus::Pending;
            state.variables = Some(shared_vars.clone());
            state.submitted_at = Some(now);
        });
        let context = options.on_mutate.as_ref().map(|f| Arc::new(f(&variables, &cx)));
        if context.is_some() {
            self.update(|state| state.context = context.clone());
        }

        let control = RetryControl::default();
        self.inner.lock().control = Some(control.clone());
        let weak = self.me.clone();
        let run_cx = cx.clone();
        let run_vars = variables.clone();
        let config = RetryConfig {
            run: Box::new(move || mutation_fn(run_vars.clone(), &run_cx)),
            retry: options.retry.clone().unwrap_or(Retry::Count(defaults.retry)),
            retry_delay: options.retry_delay.clone().or(defaults.retry_delay.map(RetryDelay::Fixed)),
            network_mode,
            client: client.clone(),
            control,
            hooks: RetryHooks {
                on_fail: {
                    let weak = weak.clone();
                    Box::new(move |count, error| {
                        if let Some(m) = weak.upgrade() {
                            m.update(|state| {
                                state.failure_count = count;
                                state.failure_reason = Some(error.clone());
                            });
                        }
                    })
                },
                on_pause: {
                    let weak = weak.clone();
                    Box::new(move || {
                        if let Some(m) = weak.upgrade() {
                            m.update(|state| state.is_paused = true);
                        }
                    })
                },
                on_continue: {
                    let weak = weak.clone();
                    Box::new(move || {
                        if let Some(m) = weak.upgrade() {
                            m.update(|state| state.is_paused = false);
                        }
                    })
                },
            },
        };
        let (tx, rx) = oneshot::channel();
        client.runtime.spawn(Box::pin(async move {
            let (_keep, cancel) = oneshot::channel::<()>();
            let outcome = retryer::run(config, cancel).await;
            let options = me.options.lock().clone();
            let context = context.as_deref();
            let result = match outcome {
                RetryOutcome::Ok(data) => {
                    let data = Arc::new(data);
                    if let Some(f) = &options.on_success {
                        f(&data, &variables, context, &cx);
                    }
                    if let Some(f) = &options.on_settled {
                        f(Some(&data), None, &variables, context, &cx);
                    }
                    me.update(|state| {
                        state.data = Some(data.clone());
                        state.failure_count = 0;
                        state.failure_reason = None;
                        state.error = None;
                        state.status = MutationStatus::Success;
                        state.is_paused = false;
                    });
                    Ok(data)
                }
                RetryOutcome::Err(error) => {
                    if let Some(f) = &options.on_error {
                        f(&error, &variables, context, &cx);
                    }
                    if let Some(f) = &options.on_settled {
                        f(None, Some(&error), &variables, context, &cx);
                    }
                    me.update(|state| {
                        state.data = None;
                        state.error = Some(error.clone());
                        state.failure_count += 1;
                        state.failure_reason = Some(error.clone());
                        state.is_paused = false;
                        state.status = MutationStatus::Error;
                    });
                    Err(MutationError::Failed(error))
                }
                RetryOutcome::Cancelled => return,
            };
            let _ = tx.send(result);
        }));
        Box::pin(rx.map(|result| result.unwrap_or(Err(MutationError::MissingMutationFn))))
    }

    fn resume(&self) {
        let control = self.inner.lock().control.clone();
        if let Some(control) = control {
            control.resume();
        }
    }
}

trait ErasedMutation: Send + Sync {
    fn id(&self) -> u64;
    fn status(&self) -> MutationStatus;
    fn resume(&self);
}

impl<V, D, E, C> ErasedMutation for Mutation<V, D, E, C>
where
    V: Clone + Send + Sync + 'static,
    D: Send + Sync + 'static,
    E: Send + Sync + 'static,
    C: Send + Sync + 'static,
{
    fn id(&self) -> u64 {
        self.id
    }

    fn status(&self) -> MutationStatus {
        self.inner.lock().state.status
    }

    fn resume(&self) {
        Mutation::resume(self);
    }
}

/// Every live mutation, TanStack's `MutationCache`.
#[derive(Default)]
pub struct MutationCache {
    mutations: Mutex<Vec<(u64, Arc<dyn ErasedMutation>)>>,
}

impl MutationCache {
    fn add(&self, mutation: Arc<dyn ErasedMutation>) {
        self.mutations.lock().push((mutation.id(), mutation));
    }

    fn remove(&self, id: u64) {
        self.mutations.lock().retain(|(key, _)| *key != id);
    }

    /// The number of cached mutations.
    pub fn len(&self) -> usize {
        self.mutations.lock().len()
    }

    /// Whether no mutations are cached.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn pending_count(&self) -> usize {
        self.snapshot().iter().filter(|m| m.status() == MutationStatus::Pending).count()
    }

    fn snapshot(&self) -> Vec<Arc<dyn ErasedMutation>> {
        self.mutations.lock().iter().map(|(_, m)| m.clone()).collect()
    }

    pub(crate) fn on_online(&self) {
        for mutation in self.snapshot() {
            mutation.resume();
        }
    }

    /// Remove every mutation.
    pub fn clear(&self) {
        self.mutations.lock().clear();
    }
}

/// What a mutation observer reports, TanStack's `MutationObserverResult`.
pub struct MutationObserverResult<V, D, E, C> {
    /// What `on_mutate` returned.
    pub context: Option<Arc<C>>,
    /// The data from the last success.
    pub data: Option<Arc<D>>,
    /// The error from the last failure.
    pub error: Option<Arc<E>>,
    /// Failures in the current run.
    pub failure_count: u32,
    /// The last failure in the current run.
    pub failure_reason: Option<Arc<E>>,
    /// Waiting for the network.
    pub is_paused: bool,
    /// Idle, pending, success, or error.
    pub status: MutationStatus,
    /// The variables of the current run.
    pub variables: Option<Arc<V>>,
    /// When the current run started.
    pub submitted_at: Option<Instant>,
    /// `status` is idle.
    pub is_idle: bool,
    /// `status` is pending.
    pub is_pending: bool,
    /// `status` is success.
    pub is_success: bool,
    /// `status` is error.
    pub is_error: bool,
}

impl<V, D, E, C> MutationObserverResult<V, D, E, C> {
    fn from_state(state: MutationState<V, D, E, C>) -> Self {
        Self {
            is_idle: state.status == MutationStatus::Idle,
            is_pending: state.status == MutationStatus::Pending,
            is_success: state.status == MutationStatus::Success,
            is_error: state.status == MutationStatus::Error,
            context: state.context,
            data: state.data,
            error: state.error,
            failure_count: state.failure_count,
            failure_reason: state.failure_reason,
            is_paused: state.is_paused,
            status: state.status,
            variables: state.variables,
            submitted_at: state.submitted_at,
        }
    }
}

impl<V, D, E, C> Clone for MutationObserverResult<V, D, E, C> {
    fn clone(&self) -> Self {
        Self {
            context: self.context.clone(),
            data: self.data.clone(),
            error: self.error.clone(),
            failure_count: self.failure_count,
            failure_reason: self.failure_reason.clone(),
            is_paused: self.is_paused,
            status: self.status,
            variables: self.variables.clone(),
            submitted_at: self.submitted_at,
            is_idle: self.is_idle,
            is_pending: self.is_pending,
            is_success: self.is_success,
            is_error: self.is_error,
        }
    }
}

impl<V, D, E, C> fmt::Debug for MutationObserverResult<V, D, E, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MutationObserverResult")
            .field("status", &self.status)
            .field("has_data", &self.data.is_some())
            .field("has_error", &self.error.is_some())
            .field("failure_count", &self.failure_count)
            .finish()
    }
}

type MutationListener<V, D, E, C> = Arc<dyn Fn(&MutationObserverResult<V, D, E, C>) + Send + Sync>;

struct MutationObserverState<V, D, E, C> {
    options: MutationOptions<V, D, E, C>,
    mutation: Option<Arc<Mutation<V, D, E, C>>>,
    current: MutationObserverResult<V, D, E, C>,
    listeners: Vec<(u64, MutationListener<V, D, E, C>)>,
    next_listener: u64,
}

struct MutationObserverInner<V, D, E, C> {
    id: u64,
    client: QueryClient,
    me: Weak<MutationObserverInner<V, D, E, C>>,
    state: Mutex<MutationObserverState<V, D, E, C>>,
}

/// Runs mutations and reports the latest one, TanStack's `MutationObserver`.
pub struct MutationObserver<V, D, E, C = ()> {
    inner: Arc<MutationObserverInner<V, D, E, C>>,
}

impl<V, D, E, C> Clone for MutationObserver<V, D, E, C> {
    fn clone(&self) -> Self {
        Self { inner: self.inner.clone() }
    }
}

impl<V, D, E, C> MutationObserver<V, D, E, C>
where
    V: Clone + Send + Sync + 'static,
    D: Send + Sync + 'static,
    E: Send + Sync + 'static,
    C: Send + Sync + 'static,
{
    /// An observer for `options`.
    pub fn new(client: &QueryClient, options: MutationOptions<V, D, E, C>) -> Self {
        let inner = Arc::new_cyclic(|me| MutationObserverInner {
            id: client.shared.next_id(),
            client: client.clone(),
            me: me.clone(),
            state: Mutex::new(MutationObserverState {
                options,
                mutation: None,
                current: MutationObserverResult::from_state(MutationState::idle()),
                listeners: Vec::new(),
                next_listener: 0,
            }),
        });
        Self { inner }
    }

    /// The latest result.
    pub fn get_current_result(&self) -> MutationObserverResult<V, D, E, C> {
        self.inner.state.lock().current.clone()
    }

    /// Replace the options, for later runs and the running one.
    pub fn set_options(&self, options: MutationOptions<V, D, E, C>) {
        let mutation = {
            let mut state = self.inner.state.lock();
            state.options = options.clone();
            state.mutation.clone()
        };
        if let Some(mutation) = mutation {
            mutation.set_options(options);
        }
    }

    /// Call `listener` with each new result until the subscription drops.
    pub fn subscribe(&self, listener: impl Fn(&MutationObserverResult<V, D, E, C>) + Send + Sync + 'static) -> QuerySubscription {
        let id = {
            let mut state = self.inner.state.lock();
            let id = state.next_listener;
            state.next_listener += 1;
            state.listeners.push((id, Arc::new(listener)));
            id
        };
        let weak = Arc::downgrade(&self.inner);
        QuerySubscription::new(move || {
            if let Some(inner) = weak.upgrade() {
                let (empty, mutation) = {
                    let mut state = inner.state.lock();
                    state.listeners.retain(|(listener, _)| *listener != id);
                    (state.listeners.is_empty(), state.mutation.clone())
                };
                if empty && let Some(mutation) = mutation {
                    mutation.remove_observer(inner.id);
                }
            }
        })
    }

    /// Start a new run. The returned future reports its result; the run
    /// continues if it is dropped.
    pub fn mutate(&self, variables: V) -> BoxFuture<Result<Arc<D>, MutationError<E>>> {
        let Some(link) = self.inner.me.upgrade() else {
            return Box::pin(futures::future::ready(Err(MutationError::MissingMutationFn)));
        };
        let (previous, options) = {
            let mut state = self.inner.state.lock();
            (state.mutation.take(), state.options.clone())
        };
        if let Some(previous) = previous {
            previous.remove_observer(self.inner.id);
        }
        let mutation = Mutation::new(&self.inner.client.shared, options);
        mutation.add_observer(link);
        self.inner.state.lock().mutation = Some(mutation.clone());
        mutation.execute(variables)
    }

    /// Detach from the current run and report idle.
    pub fn reset(&self) {
        let previous = self.inner.state.lock().mutation.take();
        if let Some(previous) = previous {
            previous.remove_observer(self.inner.id);
        }
        self.inner.on_mutation_update();
    }
}

impl<V, D, E, C> MutationLink for MutationObserverInner<V, D, E, C>
where
    V: Clone + Send + Sync + 'static,
    D: Send + Sync + 'static,
    E: Send + Sync + 'static,
    C: Send + Sync + 'static,
{
    fn id(&self) -> u64 {
        self.id
    }

    fn on_mutation_update(&self) {
        let (listeners, result) = {
            let mut st = self.state.lock();
            let state = st.mutation.as_ref().map(|m| m.state()).unwrap_or_else(MutationState::idle);
            st.current = MutationObserverResult::from_state(state);
            let listeners: Vec<_> = st.listeners.iter().map(|(_, l)| l.clone()).collect();
            (listeners, st.current.clone())
        };
        for listener in listeners {
            listener(&result);
        }
    }
}

#[cfg(test)]
#[path = "mutation.test.rs"]
mod tests;
