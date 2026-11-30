//! Helpers for the query tests: a client on the test executor, fake-timer
//! steps, and a way to read a future's result later.

#![allow(dead_code)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use gpui::{BackgroundExecutor, TestAppContext};
use gpui_utils::query::{DefaultOptions, GpuiRuntime, QueryClient, QueryKey};
use parking_lot::Mutex;

pub fn client(cx: &TestAppContext) -> QueryClient {
    QueryClient::new(Arc::new(GpuiRuntime::from(cx.executor())))
}

pub fn client_with(cx: &TestAppContext, defaults: DefaultOptions) -> QueryClient {
    QueryClient::with_defaults(Arc::new(GpuiRuntime::from(cx.executor())), defaults)
}

/// A fresh key, like TanStack's `queryKey()` test helper.
pub fn query_key<T, E>() -> QueryKey<T, E> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    gpui_utils::query_key![format!("query_{n}")]
}

pub fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Resolve after `n` fake milliseconds.
pub fn sleep(executor: &BackgroundExecutor, n: u64) -> gpui::Task<()> {
    executor.timer(ms(n))
}

/// Run everything that is ready now, like awaiting a resolved promise.
pub fn flush(cx: &TestAppContext) {
    cx.executor().run_until_parked();
}

/// `vi.advanceTimersByTimeAsync(n)`: move the clock in 1ms steps, running
/// ready work after each.
pub fn advance(cx: &TestAppContext, n: u64) {
    flush(cx);
    let step = if n > 10_000 { n / 1000 } else { 1 };
    let mut done = 0;
    while done < n {
        let next = step.min(n - done);
        cx.executor().advance_clock(ms(next));
        flush(cx);
        done += next;
    }
}

/// A future's result, filled in once it resolves.
pub struct Promise<R>(Arc<Mutex<Option<R>>>);

impl<R> Promise<R> {
    pub fn is_settled(&self) -> bool {
        self.0.lock().is_some()
    }

    pub fn take(&self) -> R {
        self.0.lock().take().expect("promise not settled")
    }
}

impl<R: Clone> Promise<R> {
    pub fn get(&self) -> Option<R> {
        self.0.lock().clone()
    }
}

pub fn spawn<R: Send + 'static>(cx: &TestAppContext, future: impl std::future::Future<Output = R> + Send + 'static) -> Promise<R> {
    let slot = Arc::new(Mutex::new(None));
    let fill = slot.clone();
    cx.executor()
        .spawn(async move {
            let value = future.await;
            *fill.lock() = Some(value);
        })
        .detach();
    Promise(slot)
}

/// Records calls, like `vi.fn()`.
#[derive(Clone, Default)]
pub struct Calls<A>(Arc<Mutex<Vec<A>>>);

impl<A: Clone> Calls<A> {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(Vec::new())))
    }
    pub fn push(&self, a: A) {
        self.0.lock().push(a);
    }
    pub fn count(&self) -> usize {
        self.0.lock().len()
    }
    pub fn all(&self) -> Vec<A> {
        self.0.lock().clone()
    }
    pub fn last(&self) -> Option<A> {
        self.0.lock().last().cloned()
    }
}

/// A plain test error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestError(pub String);

impl TestError {
    pub fn new(message: &str) -> Self {
        Self(message.to_string())
    }
}

impl std::fmt::Display for TestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Counts calls, like a `vi.fn()` query function.
#[derive(Clone, Default)]
pub struct Counter(Arc<std::sync::atomic::AtomicUsize>);

impl Counter {
    pub fn hit(&self) -> usize {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }
    pub fn get(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

/// A query function that counts its calls and resolves with `value` at once.
#[allow(clippy::type_complexity)]
pub fn counted<T, E>(
    value: T,
) -> (Counter, impl Fn(gpui_utils::query::QueryFunctionContext<T, E>) -> futures::future::Ready<Result<T, E>> + Send + Sync + 'static)
where
    T: Clone + Send + Sync + 'static,
    E: Send + 'static,
{
    let counter = Counter::default();
    let calls = counter.clone();
    (counter, move |_| {
        calls.hit();
        futures::future::ready(Ok(value.clone()))
    })
}

/// A query function that resolves with `value` after `delay` fake milliseconds.
pub fn delayed<T, E>(
    executor: &BackgroundExecutor,
    delay: u64,
    value: T,
) -> impl Fn(gpui_utils::query::QueryFunctionContext<T, E>) -> gpui_utils::query::BoxFuture<Result<T, E>> + Send + Sync + 'static
where
    T: Clone + Send + Sync + 'static,
    E: Send + 'static,
{
    let executor = executor.clone();
    move |_| {
        let executor = executor.clone();
        let value = value.clone();
        Box::pin(async move {
            executor.timer(ms(delay)).await;
            Ok(value)
        })
    }
}
