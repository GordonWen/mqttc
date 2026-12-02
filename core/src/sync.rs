//! Poison-tolerant locking for state shared with worker threads.
//!
//! The release profile aborts on panic, so a poisoned mutex is only observable
//! in tests; recovering the data there beats failing a second test with an
//! unrelated panic.

use std::sync::{Mutex, MutexGuard, PoisonError};

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
