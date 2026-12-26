//! Lock-free queue from the game thread to the audio thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};

/// Words per message.
pub const WORDS: usize = 10;

pub type Message = [u32; WORDS];

struct Ring {
    slots: Box<[[AtomicU32; WORDS]]>,
    /// Total messages ever written and read. Only their difference matters.
    written: AtomicUsize,
    read: AtomicUsize,
}

pub struct Sender(Arc<Ring>);

pub struct Receiver(Arc<Ring>);

pub fn channel(capacity: usize) -> (Sender, Receiver) {
    let slots = (0..capacity.next_power_of_two())
        .map(|_| std::array::from_fn(|_| AtomicU32::new(0)))
        .collect();
    let ring = Arc::new(Ring {
        slots,
        written: AtomicUsize::new(0),
        read: AtomicUsize::new(0),
    });
    (Sender(ring.clone()), Receiver(ring))
}

impl Sender {
    /// Returns false when the audio thread is so far behind that the queue is full. Dropping a
    /// sound is then better than playing it late.
    pub fn send(&mut self, message: Message) -> bool {
        let ring = &*self.0;
        let at = ring.written.load(Relaxed);
        if at.wrapping_sub(ring.read.load(Acquire)) >= ring.slots.len() {
            return false;
        }
        let slot = &ring.slots[at & (ring.slots.len() - 1)];
        for (word, value) in slot.iter().zip(message) {
            word.store(value, Relaxed);
        }
        ring.written.store(at.wrapping_add(1), Release);
        true
    }
}

impl Receiver {
    pub fn receive(&mut self) -> Option<Message> {
        let ring = &*self.0;
        let at = ring.read.load(Relaxed);
        if at == ring.written.load(Acquire) {
            return None;
        }
        let slot = &ring.slots[at & (ring.slots.len() - 1)];
        let message = std::array::from_fn(|i| slot[i].load(Relaxed));
        ring.read.store(at.wrapping_add(1), Release);
        Some(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_queue_refuses_and_recovers() {
        let (mut tx, mut rx) = channel(4);
        for i in 0..4 {
            assert!(tx.send([i; WORDS]));
        }
        assert!(!tx.send([9; WORDS]));
        assert_eq!(rx.receive(), Some([0; WORDS]));
        assert!(tx.send([4; WORDS]));
        for i in 1..5 {
            assert_eq!(rx.receive(), Some([i; WORDS]));
        }
        assert_eq!(rx.receive(), None);
    }

    #[test]
    fn order_survives_two_threads() {
        let (mut tx, mut rx) = channel(16);
        let writer = std::thread::spawn(move || {
            for i in 0..20_000u32 {
                while !tx.send([i; WORDS]) {
                    std::thread::yield_now();
                }
            }
        });
        let mut next = 0;
        while next < 20_000 {
            match rx.receive() {
                Some(message) => {
                    assert_eq!(message, [next; WORDS]);
                    next += 1;
                }
                None => std::thread::yield_now(),
            }
        }
        writer.join().unwrap();
    }
}
