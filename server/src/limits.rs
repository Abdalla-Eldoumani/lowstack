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
        let now = Instant::now();
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if all.len() >= MOST_KEYS {
            // Whoever has not been here for an hour has a full bucket anyway.
            all.retain(|_, (_, seen)| now.duration_since(*seen).as_secs() < 3600);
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
