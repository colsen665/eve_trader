//! Stops a job when ESI answers none of its first requests (ADR 0026).

use crate::esi::EsiError;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tokio::sync::Notify;

/// How many first requests have to fail, each after its retries, with nothing answered before the
/// job stops. A job with fewer first requests stops when all of them have failed.
pub const UNANSWERED: usize = 2;

/// When EVE's daily downtime starts, and the end of the time in which it is named, in seconds of
/// the day in UTC. The end is not measured.
const DOWNTIME: (i64, i64) = (11 * 3600, 11 * 3600 + 30 * 60);

/// Watches the first requests of one job: the first page of each book, and each listing of one
/// type.
#[derive(Debug)]
pub struct Watch {
    threshold: usize,
    failed: AtomicUsize,
    answered: AtomicBool,
    tripped: AtomicBool,
    notify: Notify,
}

impl Watch {
    /// For a job with `first` first requests.
    pub fn new(first: usize) -> Arc<Self> {
        Arc::new(Self {
            threshold: UNANSWERED.min(first).max(1),
            failed: AtomicUsize::new(0),
            answered: AtomicBool::new(false),
            tripped: AtomicBool::new(false),
            notify: Notify::new(),
        })
    }

    /// Takes in how a first request ended. Anything ESI answered, a refusal or an error included,
    /// shows that it is there.
    pub fn note<T>(&self, result: &Result<T, EsiError>) {
        match result {
            Err(error) if error.is_unanswered() => {
                let failed = self.failed.fetch_add(1, Ordering::SeqCst) + 1;
                if failed >= self.threshold && !self.answered.load(Ordering::SeqCst) {
                    self.tripped.store(true, Ordering::SeqCst);
                    self.notify.notify_waiters();
                }
            }
            Err(EsiError::Task(_)) => {}
            _ => self.answered.store(true, Ordering::SeqCst),
        }
    }

    async fn tripped(&self) {
        loop {
            let notified = self.notify.notified();
            if self.tripped.load(Ordering::SeqCst) {
                return;
            }
            notified.await;
        }
    }

    /// Runs `work` until it ends, or until ESI looks unavailable, which drops it and with it every
    /// request it has in flight.
    pub async fn run<T>(&self, work: impl Future<Output = T>) -> Result<T, Unavailable> {
        tokio::select! {
            biased;
            () = self.tripped() => Err(Unavailable {
                failed: self.failed.load(Ordering::SeqCst),
                at: crate::esi::unix_now(),
            }),
            done = work => Ok(done),
        }
    }
}

/// A job was stopped since ESI answered none of its first requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unavailable {
    /// The first requests that had failed.
    pub failed: usize,
    /// In unix seconds.
    pub at: i64,
}

impl Unavailable {
    /// Whether it happened within half an hour of the start of EVE's daily downtime.
    pub fn in_downtime(&self) -> bool {
        let second = self.at.rem_euclid(86_400);
        (DOWNTIME.0..DOWNTIME.1).contains(&second)
    }

    /// The time of day in UTC, as `11:04`.
    fn time(&self) -> String {
        let second = self.at.rem_euclid(86_400);
        format!("{:02}:{:02}", second / 3600, second / 60 % 60)
    }

    /// What fits in the view's footer.
    pub fn short(&self) -> String {
        match self.in_downtime() {
            true => {
                "Stopped: ESI looks unavailable. EVE's daily downtime starts at 11:00 UTC. See w"
                    .to_string()
            }
            false => "Stopped: ESI looks unavailable. Nothing was changed. See w".to_string(),
        }
    }
}

impl fmt::Display for Unavailable {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let requests = match self.failed {
            1 => "1 request".to_string(),
            count => format!("{count} requests"),
        };
        write!(
            out,
            "ESI looks unavailable: {requests} got only server errors or no answer through their \
             retries, before any was answered"
        )?;
        if self.in_downtime() {
            write!(
                out,
                ". EVE's daily downtime starts at 11:00 UTC, and it is {} UTC",
                self.time()
            )?;
        }
        Ok(())
    }
}

// Native only: tokio's runtime.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::time::Duration;

    fn unanswered() -> Result<(), EsiError> {
        Err(EsiError::Throttle { status: 504 })
    }

    fn tripped(watch: &Watch) -> bool {
        watch.tripped.load(Ordering::SeqCst)
    }

    #[test]
    fn two_failures_before_any_answer_trip_it() {
        let watch = Watch::new(80);
        watch.note(&unanswered());
        assert!(!tripped(&watch), "one is not enough");
        watch.note(&unanswered());
        assert!(tripped(&watch));
    }

    #[test]
    fn an_answer_first_keeps_it_from_tripping() {
        for answer in [
            Ok(()),
            Err(EsiError::Esi {
                status: 404,
                message: String::new(),
            }),
            Err(EsiError::Throttle { status: 420 }),
            Err(EsiError::RateLimit {
                remain: 0,
                reset: 5,
            }),
        ] {
            let watch = Watch::new(80);
            watch.note(&unanswered());
            watch.note(&answer);
            for _ in 0..5 {
                watch.note(&unanswered());
            }
            assert!(!tripped(&watch), "{answer:?}");
        }
    }

    #[test]
    fn a_failed_task_is_neither() {
        let watch = Watch::new(80);
        watch.note::<()>(&Err(EsiError::Task("cancelled".to_string())));
        watch.note(&unanswered());
        assert!(!tripped(&watch), "not counted as a failure");
        watch.note(&unanswered());
        assert!(tripped(&watch), "nor as an answer");
    }

    #[test]
    fn a_job_of_one_request_stops_when_it_fails() {
        let watch = Watch::new(1);
        watch.note(&unanswered());
        assert!(tripped(&watch));
        let empty = Watch::new(0);
        assert!(!tripped(&empty));
    }

    #[tokio::test]
    async fn a_trip_drops_the_work() {
        let watch = Watch::new(2);
        let trip = async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            watch.note(&unanswered());
            watch.note(&unanswered());
            std::future::pending::<()>().await;
        };
        let stopped = tokio::time::timeout(Duration::from_secs(5), watch.run(trip)).await;
        let stopped = stopped.expect("the work was dropped").unwrap_err();
        assert_eq!(stopped.failed, 2);
        let done = watch.run(async { 7 }).await;
        assert!(done.is_err(), "a tripped watch stops what comes after");
        assert_eq!(Watch::new(2).run(async { 7 }).await, Ok(7));
    }

    #[test]
    fn the_downtime_is_named_from_eleven_for_half_an_hour() {
        // 2026-12-02 00:00:00 UTC.
        let day = 1_796_169_600;
        let at = |hours: i64, minutes: i64, seconds: i64| Unavailable {
            failed: 2,
            at: day + hours * 3600 + minutes * 60 + seconds,
        };
        for (time, named) in [
            (at(10, 59, 59), false),
            (at(11, 0, 0), true),
            (at(11, 5, 41), true),
            (at(11, 29, 59), true),
            (at(11, 30, 0), false),
            (at(23, 0, 0), false),
        ] {
            assert_eq!(time.in_downtime(), named, "{}", time.time());
            let text = time.to_string();
            assert_eq!(text.contains("downtime"), named, "{text}");
            assert_eq!(time.short().contains("downtime"), named);
            assert!(time.short().chars().count() <= 80);
        }
        assert_eq!(
            at(11, 5, 41).to_string(),
            "ESI looks unavailable: 2 requests got only server errors or no answer through their \
             retries, before any was answered. EVE's daily downtime starts at 11:00 UTC, and it is \
             11:05 UTC"
        );
        let one = Unavailable {
            failed: 1,
            ..at(9, 0, 0)
        };
        assert!(
            one.to_string()
                .starts_with("ESI looks unavailable: 1 request got")
        );
    }
}
