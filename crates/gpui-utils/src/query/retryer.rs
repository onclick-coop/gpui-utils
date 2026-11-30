//! TanStack's retryer: run a function, retry on failure, pause while offline
//! or unfocused, and stop on cancel.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use futures::channel::oneshot;
use futures::future::{Either, select};
use parking_lot::Mutex;

use super::client::ClientShared;
use super::types::{BoxFuture, NetworkMode, Retry, RetryDelay, default_retry_delay};

pub(crate) enum RetryOutcome<T, E> {
    Ok(T),
    Err(Arc<E>),
    Cancelled,
}

/// Shared controls for one run, held by its owner.
#[derive(Clone, Default)]
pub(crate) struct RetryControl {
    pub retry_cancelled: Arc<AtomicBool>,
    continue_slot: Arc<Mutex<Option<oneshot::Sender<()>>>>,
}

impl RetryControl {
    /// Wake a paused run, as TanStack's `continue()`.
    pub fn resume(&self) {
        if let Some(tx) = self.continue_slot.lock().take() {
            let _ = tx.send(());
        }
    }
}

type OnFail<E> = Box<dyn Fn(u32, &Arc<E>) + Send + Sync>;

pub(crate) struct RetryHooks<E> {
    pub on_fail: OnFail<E>,
    pub on_pause: Box<dyn Fn() + Send + Sync>,
    pub on_continue: Box<dyn Fn() + Send + Sync>,
}

pub(crate) fn can_fetch(client: &ClientShared, mode: NetworkMode) -> bool {
    mode == NetworkMode::Always || client.is_online()
}

fn can_continue(client: &ClientShared, mode: NetworkMode) -> bool {
    client.is_focused() && can_fetch(client, mode)
}

pub(crate) struct RetryConfig<T, E> {
    pub run: Box<dyn Fn() -> BoxFuture<Result<T, E>> + Send + Sync>,
    pub retry: Retry<E>,
    pub retry_delay: Option<RetryDelay<E>>,
    pub network_mode: NetworkMode,
    pub client: Arc<ClientShared>,
    pub control: RetryControl,
    pub hooks: RetryHooks<E>,
}

/// Run until success, final failure, or `cancel` fires. Dropping the cancel
/// sender counts as a cancel.
pub(crate) async fn run<T, E>(config: RetryConfig<T, E>, mut cancel: oneshot::Receiver<()>) -> RetryOutcome<T, E>
where
    T: Send + 'static,
    E: Send + Sync + 'static,
{
    let client = config.client.clone();
    let mode = config.network_mode;
    let mut failure_count = 0u32;
    if !can_fetch(&client, mode) && !pause(&config, &mut cancel, |c| can_fetch(c, mode)).await {
        return RetryOutcome::Cancelled;
    }
    loop {
        let attempt = (config.run)();
        let error = match select(attempt, &mut cancel).await {
            Either::Left((Ok(value), _)) => return RetryOutcome::Ok(value),
            Either::Left((Err(error), _)) => Arc::new(error),
            Either::Right(_) => return RetryOutcome::Cancelled,
        };
        let delay = match &config.retry_delay {
            Some(delay) => delay.delay(failure_count, &error),
            None => default_retry_delay(failure_count),
        };
        let should_retry = config.retry.should_retry(failure_count, &error);
        if config.control.retry_cancelled.load(Ordering::SeqCst) || !should_retry {
            return RetryOutcome::Err(error);
        }
        failure_count += 1;
        (config.hooks.on_fail)(failure_count, &error);
        let runtime = client.runtime.clone();
        let sleep = runtime.sleep_until(super::types::add_duration(runtime.now(), delay).unwrap_or_else(|| runtime.now()));
        if let Either::Right(_) = select(sleep, &mut cancel).await {
            return RetryOutcome::Cancelled;
        }
        if !can_continue(&client, mode) && !pause(&config, &mut cancel, |c| can_continue(c, mode)).await {
            return RetryOutcome::Cancelled;
        }
        if config.control.retry_cancelled.load(Ordering::SeqCst) {
            return RetryOutcome::Err(error);
        }
    }
}

/// Wait until resumed while `ready` holds. Returns false on cancel.
async fn pause<T, E>(config: &RetryConfig<T, E>, cancel: &mut oneshot::Receiver<()>, ready: impl Fn(&ClientShared) -> bool) -> bool {
    (config.hooks.on_pause)();
    loop {
        let (tx, rx) = oneshot::channel();
        *config.control.continue_slot.lock() = Some(tx);
        // The state may have changed between the check and storing the slot.
        if ready(&config.client) {
            config.control.continue_slot.lock().take();
            break;
        }
        match select(rx, &mut *cancel).await {
            Either::Left(_) => {
                if ready(&config.client) {
                    break;
                }
            }
            Either::Right(_) => return false,
        }
    }
    (config.hooks.on_continue)();
    true
}
