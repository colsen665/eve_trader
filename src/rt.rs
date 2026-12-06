//! What the library needs from an async runtime and a clock, for each target (ADR 0027).
//!
//! Natively that is tokio's runtime and `std::time`. In the browser (`wasm32`) there is one thread,
//! the page's event loop, and no tokio runtime: spawned futures run through
//! `wasm_bindgen_futures::spawn_local`, timers through `setTimeout` (`gloo-timers`), and the clock
//! through `performance.now()` and `Date.now()` (`web-time`), since `std::time::Instant::now()`
//! and `SystemTime::now()` panic on `wasm32-unknown-unknown`. Work that natively goes to a blocking
//! thread runs inline there, on the page's thread.
//!
//! What is here:
//! - [`JoinSet`], with [`TaskId`] and [`JoinError`]: tokio's natively; on `wasm32` the part of
//!   tokio's API the library uses, over `spawn_local`. Dropping a set stops its tasks on both.
//! - [`spawn_blocking`]: tokio's natively; on `wasm32` it runs the work when awaited.
//! - [`spawn`], with the [`Task`] it returns, whose [`Task::abort`] stops it: tokio's natively; on
//!   `wasm32` over `spawn_local`, which has no abort, so the future is raced with a stop signal.
//! - [`MaybeSend`]: `Send` natively, nothing on `wasm32`, for bounds on what is spawned.
//! - [`time`]: `sleep`, `sleep_until`, and the `Instant` they wake at. Natively tokio's.
//! - [`clock`]: `Instant`, `SystemTime`, and `UNIX_EPOCH`, for elapsed and wall-clock time outside
//!   the timers. `std::time`'s natively.
//! - [`process_id`]: what names a temporary file, as `std::process::id()` panics on `wasm32`.
//!
//! tokio's `Semaphore`, `Mutex`, `Notify`, `mpsc`, `OnceCell`, and `select!` need no runtime, so
//! both targets use them from tokio directly.
//!
//! On `wasm32` a panic aborts the module rather than failing one task, so [`JoinError`] has no
//! values there.

pub use imp::{JoinError, JoinSet, MaybeSend, Task, TaskId, spawn, spawn_blocking};

/// Elapsed and wall-clock time.
pub mod clock {
    #[cfg(not(target_arch = "wasm32"))]
    pub use std::time::{Instant, SystemTime, UNIX_EPOCH};
    #[cfg(target_arch = "wasm32")]
    pub use web_time::{Instant, SystemTime, UNIX_EPOCH};
}

/// What names a temporary file of this run, so that two runs writing the same file do not share
/// one: the process ID natively. On `wasm32` it is 0, since `std::process::id()` panics there.
/// The browser has no file system either, so a write that names its file with this fails there
/// with an error, after this call rather than in it.
pub fn process_id() -> u32 {
    #[cfg(not(target_arch = "wasm32"))]
    return std::process::id();
    #[cfg(target_arch = "wasm32")]
    return 0;
}

/// Timers, and the instant type they wake at. Natively that is tokio's, which follows tokio's clock.
pub mod time {
    #[cfg(not(target_arch = "wasm32"))]
    pub use tokio::time::{Instant, sleep, sleep_until};

    #[cfg(target_arch = "wasm32")]
    pub use web_time::Instant;

    /// Waits for `duration`. `setTimeout` takes whole milliseconds up to `i32::MAX`, and fires at
    /// once past that, so the wait is rounded up, to not end before `duration`, and capped.
    #[cfg(target_arch = "wasm32")]
    pub async fn sleep(duration: std::time::Duration) {
        let millis = duration.as_nanos().div_ceil(1_000_000);
        let millis = u32::try_from(millis)
            .unwrap_or(u32::MAX)
            .min(i32::MAX as u32);
        gloo_timers::future::TimeoutFuture::new(millis).await;
    }

    /// Waits until `deadline`, at once when it has passed.
    #[cfg(target_arch = "wasm32")]
    pub async fn sleep_until(deadline: Instant) {
        sleep(deadline.saturating_duration_since(Instant::now())).await;
    }
}

/// A future that can be stopped from outside, for a runtime that cannot abort what it runs.
#[cfg(any(test, target_arch = "wasm32"))]
mod stoppable {
    use std::cell::Cell;
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll};
    use tokio::sync::oneshot;

    /// What stops the future of [`stoppable`].
    pub struct Stop(Cell<Option<oneshot::Sender<()>>>);

    impl Stop {
        /// Stops the future at its next poll, which this wakes it for, so a future waiting on a
        /// response or a timer does not wait for it first. Once stopped, or finished, it stays so.
        pub fn stop(&self) {
            if let Some(sender) = self.0.take() {
                let _ = sender.send(());
            }
        }
    }

    /// `future`, which ends without finishing when its [`Stop`] says so, and drops `future`
    /// there, with what it holds, rather than when the runtime drops this. Dropping the `Stop`
    /// without stopping leaves it to run to its end.
    pub struct UntilStopped<F> {
        /// `None` once stopped.
        future: Option<Pin<Box<F>>>,
        /// `None` once the `Stop` was dropped.
        stop: Option<oneshot::Receiver<()>>,
    }

    impl<F: Future<Output = ()>> Future for UntilStopped<F> {
        type Output = ();

        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            let this = &mut *self;
            if let Some(stop) = &mut this.stop {
                match Pin::new(stop).poll(cx) {
                    Poll::Ready(Ok(())) => {
                        this.stop = None;
                        this.future = None;
                    }
                    Poll::Ready(Err(_)) => this.stop = None,
                    Poll::Pending => {}
                }
            }
            match &mut this.future {
                Some(future) => future.as_mut().poll(cx),
                None => Poll::Ready(()),
            }
        }
    }

    pub fn stoppable<F: Future<Output = ()>>(future: F) -> (Stop, UntilStopped<F>) {
        let (sender, receiver) = oneshot::channel();
        let until = UntilStopped {
            future: Some(Box::pin(future)),
            stop: Some(receiver),
        };
        (Stop(Cell::new(Some(sender))), until)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::future::Future;
    pub use tokio::task::{Id as TaskId, JoinError, JoinSet, spawn_blocking};

    /// `Send` natively, where spawned tasks can move between the runtime's threads. Nothing in
    /// the browser, where they cannot, and where reqwest's fetch futures are not `Send`.
    pub trait MaybeSend: Send {}

    impl<T: Send> MaybeSend for T {}

    /// A task started by [`spawn`]. Dropping it leaves the task running.
    pub struct Task(tokio::task::JoinHandle<()>);

    impl Task {
        /// Stops the task at its next await, if it has not finished.
        pub fn abort(&self) {
            self.0.abort();
        }
    }

    /// Runs `future` on its own, on tokio's runtime. It must be called inside the runtime, which
    /// includes its blocking threads.
    pub fn spawn<F>(future: F) -> Task
    where
        F: Future<Output = ()> + MaybeSend + 'static,
    {
        Task(tokio::spawn(future))
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    pub use super::local::{JoinError, JoinSet, TaskId};
    use std::future::Future;

    /// `Send` natively, where spawned tasks can move between the runtime's threads. Nothing in
    /// the browser, where they cannot, and where reqwest's fetch futures are not `Send`.
    pub trait MaybeSend {}

    impl<T> MaybeSend for T {}

    /// A task started by [`spawn`]. Dropping it leaves the task running.
    pub struct Task(super::stoppable::Stop);

    impl Task {
        /// Stops the task at its next await, if it has not finished: the page's event loop polls
        /// it once more, and it ends there, dropping the future without polling it again. What the
        /// future holds goes with it, and a [`JoinSet`] among that stops its own tasks.
        pub fn abort(&self) {
            self.0.stop();
        }
    }

    /// Runs `future` on its own, on the page's event loop.
    pub fn spawn<F>(future: F) -> Task
    where
        F: Future<Output = ()> + MaybeSend + 'static,
    {
        let (stop, until) = super::stoppable::stoppable(future);
        wasm_bindgen_futures::spawn_local(until);
        Task(stop)
    }

    /// Runs `work` on the page's thread when awaited, as there is no other. Natively it goes to
    /// tokio's blocking threads. A long `work` holds up the page's drawing and input meanwhile.
    pub async fn spawn_blocking<F, R>(work: F) -> Result<R, JoinError>
    where
        F: FnOnce() -> R,
    {
        Ok(work())
    }
}

/// tokio's `JoinSet` for a runtime that runs every task on one thread and cannot abort one: the
/// page's event loop on `wasm32`. Natively only the tests build it, and run it on tokio's
/// `LocalSet`.
#[cfg(any(test, target_arch = "wasm32"))]
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
mod local {
    use super::stoppable::{Stop, stoppable};
    use std::collections::HashMap;
    use std::future::Future;
    use tokio::sync::mpsc;

    /// Runs `task` on its own on this thread: on the page's event loop on `wasm32`, natively on
    /// the `LocalSet` the tests run in.
    fn spawn_local(task: impl Future<Output = ()> + 'static) {
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(task);
        #[cfg(not(target_arch = "wasm32"))]
        drop(tokio::task::spawn_local(task));
    }

    /// Names a task of a [`JoinSet`], as tokio's `task::Id` does.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct TaskId(u64);

    /// How a task failed apart from its output, which in the browser it cannot do:
    /// `wasm32-unknown-unknown` aborts on a panic, which stops the whole module. So this has no
    /// values, and only mirrors tokio's `JoinError` for the code that handles one natively.
    #[derive(Debug)]
    pub enum JoinError {}

    impl JoinError {
        pub fn id(&self) -> TaskId {
            match *self {}
        }
    }

    impl std::fmt::Display for JoinError {
        fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match *self {}
        }
    }

    impl std::error::Error for JoinError {}

    /// What [`JoinSet::spawn`] returns, for the task's ID, as tokio's `AbortHandle` does. The
    /// library stops no single task of a set, so there is nothing else to it; dropping the set
    /// stops them all.
    pub struct Spawned(TaskId);

    impl Spawned {
        pub fn id(&self) -> TaskId {
            self.0
        }
    }

    /// The part of tokio's `JoinSet` the library uses, over `spawn_local`. Each task sends its
    /// output back on a channel when it finishes, so outputs are joined in the order the tasks
    /// finish, as tokio's are.
    ///
    /// Dropping the set stops each task it has not joined, as dropping tokio's set aborts them:
    /// the task is polled once more and drops its future there, with what the future holds,
    /// such as a request in flight, a place in a semaphore's queue, or a set of its own, which
    /// in turn stops its tasks. What is stopped sends nothing back.
    pub struct JoinSet<T> {
        next_id: u64,
        /// What stops each task that has not been joined, so the set holds no more than it has
        /// running or waiting to be joined.
        stops: HashMap<TaskId, Stop>,
        sender: mpsc::UnboundedSender<(TaskId, T)>,
        receiver: mpsc::UnboundedReceiver<(TaskId, T)>,
    }

    impl<T: 'static> Default for JoinSet<T> {
        fn default() -> Self {
            Self::new()
        }
    }

    impl<T: 'static> JoinSet<T> {
        pub fn new() -> Self {
            let (sender, receiver) = mpsc::unbounded_channel();
            Self {
                next_id: 0,
                stops: HashMap::new(),
                sender,
                receiver,
            }
        }

        /// The tasks spawned on the set that have not been joined yet.
        pub fn len(&self) -> usize {
            self.stops.len()
        }

        /// Whether every task spawned on the set has been joined.
        pub fn is_empty(&self) -> bool {
            self.stops.is_empty()
        }

        pub fn spawn<F>(&mut self, task: F) -> Spawned
        where
            F: Future<Output = T> + 'static,
        {
            let id = TaskId(self.next_id);
            self.next_id += 1;
            let sender = self.sender.clone();
            let (stop, until) = stoppable(async move {
                // The receiver goes only with the set, which stops this first, so the send does
                // not fail; and if it did, nobody would want the output.
                let _ = sender.send((id, task.await));
            });
            spawn_local(until);
            self.stops.insert(id, stop);
            Spawned(id)
        }

        /// The next task to finish, with its ID, or `None` when every task has been joined.
        pub async fn join_next_with_id(&mut self) -> Option<Result<(TaskId, T), JoinError>> {
            if self.stops.is_empty() {
                return None;
            }
            let joined = self
                .receiver
                .recv()
                .await
                .expect("the set holds a sender, so the channel stays open");
            self.stops.remove(&joined.0);
            Some(Ok(joined))
        }

        /// The output of the next task to finish, or `None` when every task has been joined.
        pub async fn join_next(&mut self) -> Option<Result<T, JoinError>> {
            let joined = self.join_next_with_id().await?;
            Some(joined.map(|(_, output)| output))
        }
    }

    impl<T> Drop for JoinSet<T> {
        fn drop(&mut self) {
            for stop in self.stops.values() {
                stop.stop();
            }
        }
    }
}

// Native only: tokio's runtime.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::local::JoinSet as LocalJoinSet;
    use super::stoppable::stoppable;
    use std::sync::Arc;
    use std::time::Duration;
    use tokio::sync::Semaphore;
    use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

    /// A job that says it started, and says it finished after `wait`. Its sender goes when it ends
    /// or is dropped, which closes the channel.
    async fn job(sender: UnboundedSender<&'static str>, wait: Duration) {
        let _ = sender.send("started");
        tokio::time::sleep(wait).await;
        let _ = sender.send("finished");
    }

    /// What the job said until it ended or was dropped. A job that does neither within 5 seconds
    /// fails the test.
    async fn said(receiver: &mut UnboundedReceiver<&'static str>) -> Vec<&'static str> {
        let mut said = Vec::new();
        let all = async {
            while let Some(line) = receiver.recv().await {
                said.push(line);
            }
        };
        tokio::time::timeout(Duration::from_secs(5), all)
            .await
            .expect("the job ends");
        said
    }

    #[tokio::test]
    async fn an_aborted_task_ends_while_it_waits() {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let task = super::spawn(job(sender, Duration::from_secs(3600)));
        assert_eq!(receiver.recv().await, Some("started"));
        task.abort();
        assert_eq!(said(&mut receiver).await, Vec::<&str>::new());
    }

    #[tokio::test]
    async fn a_dropped_task_runs_to_its_end() {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        drop(super::spawn(job(sender, Duration::from_millis(10))));
        assert_eq!(said(&mut receiver).await, ["started", "finished"]);
    }

    /// The view's loop runs on a blocking thread, and starts its jobs from there.
    #[tokio::test]
    async fn a_task_can_be_spawned_from_a_blocking_thread() {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let task = super::spawn_blocking(move || super::spawn(job(sender, Duration::ZERO)));
        drop(task.await.unwrap());
        assert_eq!(said(&mut receiver).await, ["started", "finished"]);
    }

    // What `spawn` runs on `wasm32`, where the runtime has no abort, driven here by tokio.

    #[tokio::test]
    async fn a_stopped_future_ends_while_it_waits() {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let (stop, until) = stoppable(job(sender, Duration::from_secs(3600)));
        let running = tokio::spawn(until);
        assert_eq!(receiver.recv().await, Some("started"));
        stop.stop();
        assert_eq!(said(&mut receiver).await, Vec::<&str>::new());
        running.await.unwrap();
        // Stopping again does nothing.
        stop.stop();
    }

    #[tokio::test]
    async fn a_future_whose_stop_is_dropped_runs_to_its_end() {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let (stop, until) = stoppable(job(sender, Duration::from_millis(10)));
        let running = tokio::spawn(until);
        drop(stop);
        assert_eq!(said(&mut receiver).await, ["started", "finished"]);
        running.await.unwrap();
    }

    #[tokio::test]
    async fn a_future_stopped_before_its_first_poll_does_not_start() {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let (stop, until) = stoppable(job(sender, Duration::ZERO));
        stop.stop();
        until.await;
        assert_eq!(said(&mut receiver).await, Vec::<&str>::new());
    }

    // The `JoinSet` of `wasm32`, run here on tokio's `LocalSet` in place of the page's event loop.

    /// Runs `test` where the `JoinSet` of `wasm32` can spawn its tasks.
    async fn on_one_thread(test: impl std::future::Future<Output = ()>) {
        tokio::task::LocalSet::new().run_until(test).await;
    }

    #[tokio::test]
    async fn a_dropped_local_set_stops_its_task_while_it_waits() {
        on_one_thread(async {
            let (sender, mut receiver) = mpsc::unbounded_channel();
            let mut set = LocalJoinSet::new();
            set.spawn(job(sender, Duration::from_secs(3600)));
            assert_eq!(receiver.recv().await, Some("started"));
            drop(set);
            assert_eq!(said(&mut receiver).await, Vec::<&str>::new());
        })
        .await;
    }

    /// As a job holds a set of books, each with a set of pages, each holding a turn of the
    /// client's semaphore.
    #[tokio::test]
    async fn a_dropped_local_set_stops_the_sets_of_its_tasks() {
        on_one_thread(async {
            let (sender, mut receiver) = mpsc::unbounded_channel();
            let turns = Arc::new(Semaphore::new(1));
            let mut set = LocalJoinSet::new();
            let held = turns.clone();
            set.spawn(async move {
                let mut inner = LocalJoinSet::new();
                inner.spawn(async move {
                    let _turn = held.acquire().await.unwrap();
                    job(sender, Duration::from_secs(3600)).await;
                });
                while inner.join_next().await.is_some() {}
            });
            assert_eq!(receiver.recv().await, Some("started"));
            assert_eq!(turns.available_permits(), 0);
            drop(set);
            assert_eq!(said(&mut receiver).await, Vec::<&str>::new());
            let turn = tokio::time::timeout(Duration::from_secs(5), turns.acquire()).await;
            assert!(turn.expect("the turn is given back").is_ok());
        })
        .await;
    }

    #[tokio::test]
    async fn a_local_set_joins_what_finished_before_it_waited() {
        on_one_thread(async {
            let (sender, mut receiver) = mpsc::unbounded_channel();
            let mut set = LocalJoinSet::new();
            let quick = set.spawn(async { 7 }).id();
            set.spawn(async move {
                job(sender, Duration::from_secs(3600)).await;
                8
            });
            assert_eq!(set.len(), 2);
            assert_eq!(receiver.recv().await, Some("started"));
            // The quick task finished before the slow one started.
            let (id, output) = set.join_next_with_id().await.unwrap().unwrap();
            assert_eq!((id, output), (quick, 7));
            assert_eq!(set.len(), 1);
            drop(set);
            assert_eq!(said(&mut receiver).await, Vec::<&str>::new());
        })
        .await;
    }

    #[tokio::test]
    async fn a_local_set_joins_its_tasks_in_the_order_they_finish() {
        on_one_thread(async {
            let mut set = LocalJoinSet::new();
            for (output, wait) in [(1, 30), (2, 0), (3, 10)] {
                set.spawn(async move {
                    tokio::time::sleep(Duration::from_millis(wait)).await;
                    output
                });
            }
            let mut joined = Vec::new();
            let all = async {
                while let Some(output) = set.join_next().await {
                    joined.push(output.unwrap());
                }
            };
            tokio::time::timeout(Duration::from_secs(5), all)
                .await
                .expect("the set ends once each task is joined");
            assert_eq!(joined, [2, 3, 1]);
            assert!(set.is_empty());
            assert!(set.join_next().await.is_none());
        })
        .await;
    }
}
