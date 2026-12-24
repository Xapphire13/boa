use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// Stops a [`Context`](crate::Context) from running code, from any thread.
///
/// Get one with [`Context::interrupt_handle`](crate::Context::interrupt_handle).
/// Once interrupted, code running in the context stops with an error that
/// scripts can't catch the next time it calls a function, starts another
/// iteration of a loop or uses an object's internal methods. Any code run
/// later stops the same way, until the handle is [reset](Self::reset).
///
/// A single long native operation that does none of those, such as matching
/// one regular expression, runs to its end first.
#[derive(Debug, Clone, Default)]
pub struct InterruptHandle(Arc<AtomicBool>);

impl InterruptHandle {
    /// Stops the context.
    pub fn interrupt(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Lets the context run again.
    pub fn reset(&self) {
        self.0.store(false, Ordering::Relaxed);
    }

    /// Returns `true` if the context has been told to stop.
    #[inline]
    #[must_use]
    pub fn is_interrupted(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}
