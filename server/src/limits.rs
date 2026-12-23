//! How often somebody may do something, and how much work is done at once.

use crate::error::Error;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;
use tokio::sync::Semaphore;

/// Buckets that fill up again with time. A whole lab shares one address on campus, so limits by
/// address are wide, and the narrow ones are by account.
#[derive(Default)]
pub struct Limiter(Mutex<HashMap<String, (f64, Instant)>>);

const MOST_KEYS: usize = 100_000;

impl Limiter {
    /// Takes one from the bucket called `key`, which holds `burst` and gets `per_minute` back.
    pub fn take(&self, key: String, burst: u32, per_minute: u32) -> Result<(), Error> {
        self.take_at(Instant::now(), key, burst, per_minute)
    }

    fn take_at(&self, now: Instant, key: String, burst: u32, per_minute: u32) -> Result<(), Error> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if all.len() >= MOST_KEYS {
            // Whoever has not been here for an hour has a full bucket anyway. If they were all here
            // just now, somebody is flooding us, and starting over is better than running out of memory.
            all.retain(|_, (_, seen)| now.duration_since(*seen).as_secs() < 3600);
            if all.len() >= MOST_KEYS {
                all.clear();
            }
        }
        let (left, seen) = all.entry(key).or_insert((burst as f64, now));
        *left = (*left + now.duration_since(*seen).as_secs_f64() * per_minute as f64 / 60.0).min(burst as f64);
        *seen = now;
        if *left < 1.0 {
            return Err(Error::TooOften);
        }
        *left -= 1.0;
        Ok(())
    }
}

/// Programs run one for each processor. A few more may wait, and after that people are told to try
/// again, which is better than a queue nobody sees the end of.
#[derive(Clone)]
pub struct Workers {
    free: Arc<Semaphore>,
    waiting: Arc<AtomicUsize>,
}

const MOST_WAITING: usize = 256;

impl Workers {
    pub fn new(n: usize) -> Workers {
        Workers { free: Arc::new(Semaphore::new(n)), waiting: Arc::default() }
    }

    pub async fn run<T, F>(&self, f: F) -> Result<T, Error>
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
    {
        struct Leave(Arc<AtomicUsize>);
        impl Drop for Leave {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::Relaxed);
            }
        }
        let before = self.waiting.fetch_add(1, Ordering::Relaxed);
        let _leave = Leave(self.waiting.clone());
        if before >= MOST_WAITING {
            return Err(Error::Busy);
        }
        let permit = self.free.clone().acquire_owned().await.map_err(|e| Error::Broken(e.to_string()))?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            f()
        })
        .await
        .map_err(|e| Error::Broken(format!("a program broke the machine: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_bucket_fills_up_again() {
        let (l, start) = (Limiter::default(), Instant::now());
        let take = |key: &str, after| l.take_at(start + Duration::from_secs(after), key.into(), 2, 6).is_ok();
        assert!(take("a", 0) && take("a", 0) && !take("a", 0), "two at once");
        assert!(take("b", 0), "and everybody has a bucket of their own");
        assert!(!take("a", 9) && take("a", 10) && !take("a", 10), "one comes back every ten seconds");
        assert!(take("a", 9000) && take("a", 9000) && !take("a", 9000), "and never more than two are in it");
    }

    #[test]
    fn a_flood_does_not_fill_the_memory() {
        let (l, start) = (Limiter::default(), Instant::now());
        let take = |key: String, after| l.take_at(start + Duration::from_secs(after), key, 1, 1);
        let keys = || l.0.lock().unwrap().len();
        for i in 0..MOST_KEYS - 1 {
            take(i.to_string(), 0).unwrap();
        }
        take("late".into(), 3000).unwrap();
        assert_eq!(keys(), MOST_KEYS);
        take("later".into(), 3600).unwrap();
        assert_eq!(keys(), 2, "those who were here an hour ago are forgotten");
        assert!(take("late".into(), 3030).is_err(), "and the others are not");
        for i in 0..MOST_KEYS {
            let _ = take(i.to_string(), 3600);
        }
        assert!(keys() < MOST_KEYS, "{}", keys());
    }

    #[tokio::test]
    async fn a_long_queue_is_closed() {
        let workers = Workers::new(1);
        let hold = workers.free.clone().acquire_owned().await.unwrap();
        let mut waiting = vec![];
        for i in 0..MOST_WAITING {
            let w = workers.clone();
            waiting.push(tokio::spawn(async move { w.run(move || i).await }));
        }
        while workers.waiting.load(Ordering::Relaxed) < MOST_WAITING {
            tokio::task::yield_now().await;
        }
        assert!(matches!(workers.run(|| ()).await, Err(Error::Busy)));
        drop(hold);
        for (i, w) in waiting.into_iter().enumerate() {
            assert_eq!(w.await.unwrap().unwrap(), i);
        }
        workers.run(|| ()).await.expect("it opens again");
    }

    #[tokio::test]
    async fn a_broken_program_does_not_take_its_place_along() {
        let workers = Workers::new(1);
        assert!(matches!(workers.run(|| panic!("on purpose")).await, Err(Error::Broken(_))));
        workers.run(|| ()).await.expect("the next one has its turn");
        assert_eq!(workers.waiting.load(Ordering::Relaxed), 0);
    }
}
