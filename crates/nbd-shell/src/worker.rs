//! Runs blocking work (D-Bus, subprocesses, `/proc` scans) off the GTK main
//! thread and delivers the result back on it.
//!
//! The worker closure must be `Send`; the completion callback runs on the
//! main thread and may freely touch GTK widgets.

/// Spawns `work` on a worker thread; `done` runs on the main thread with its
/// result. Results are dropped if the receiving context is gone.
pub fn spawn<T, W, D>(work: W, done: D)
where
    T: Send + 'static,
    W: FnOnce() -> T + Send + 'static,
    D: FnOnce(T) + 'static,
{
    let (tx, rx) = async_channel::bounded::<T>(1);
    let spawned = std::thread::Builder::new()
        .name("nbd-worker".into())
        .spawn(move || {
            let _ = tx.send_blocking(work());
        });
    if spawned.is_err() {
        return;
    }
    glib::MainContext::default().spawn_local(async move {
        if let Ok(value) = rx.recv().await {
            done(value);
        }
    });
}
