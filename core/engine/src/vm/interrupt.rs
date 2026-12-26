use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

/// Code runs on.
const RUNNING: u8 = 0;
/// The host wants to have a look before it runs on.
const CHECKING: u8 = 1;
/// Code stops.
const INTERRUPTED: u8 = 2;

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
pub struct InterruptHandle(Arc<AtomicU8>);

impl InterruptHandle {
    /// Stops the context.
    pub fn interrupt(&self) {
        self.0.store(INTERRUPTED, Ordering::Relaxed);
    }

    /// Has the context call [`HostHooks::check`] where it would otherwise
    /// stop, unless it's stopped anyway. This allocates nothing, so an
    /// allocator can call it.
    ///
    /// [`HostHooks::check`]: crate::context::HostHooks::check
    pub fn request_check(&self) {
        let _ = self
            .0
            .compare_exchange(RUNNING, CHECKING, Ordering::Relaxed, Ordering::Relaxed);
    }

    /// Lets the context run again.
    pub fn reset(&self) {
        self.0.store(RUNNING, Ordering::Relaxed);
    }

    /// Returns `true` if the context has been told to stop.
    #[inline]
    #[must_use]
    pub fn is_interrupted(&self) -> bool {
        self.0.load(Ordering::Relaxed) == INTERRUPTED
    }

    /// Whether there's anything to do but to run on.
    #[inline]
    pub(crate) fn is_pending(&self) -> bool {
        self.0.load(Ordering::Relaxed) != RUNNING
    }

    /// Whether a check was requested, which counts as done from now on.
    pub(crate) fn take_check(&self) -> bool {
        self.0
            .compare_exchange(CHECKING, RUNNING, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    }
}
