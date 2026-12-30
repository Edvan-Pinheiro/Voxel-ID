//! Observer pattern via a queued event bus.
//!
//! Producers `emit` events; consumers (renderer, UI, autosave …) `drain` them
//! once per frame. A queue avoids `Rc<RefCell<…>>` callback webs and keeps the
//! data flow explicit and borrow-checker friendly.

/// A simple FIFO event queue.
#[derive(Debug, Clone)]
pub struct EventBus<E> {
    queue: Vec<E>,
}

impl<E> Default for EventBus<E> {
    fn default() -> Self {
        Self { queue: Vec::new() }
    }
}

impl<E> EventBus<E> {
    /// Creates an empty bus.
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues an event.
    #[inline]
    pub fn emit(&mut self, e: E) {
        self.queue.push(e);
    }

    /// Takes every queued event, leaving the bus empty.
    pub fn drain(&mut self) -> std::vec::Drain<'_, E> {
        self.queue.drain(..)
    }

    /// Queued events without consuming them.
    pub fn pending(&self) -> &[E] {
        &self.queue
    }

    /// `true` if no event is queued.
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}
