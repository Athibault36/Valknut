//! Capability IPC: cap table + multi-slot endpoints.

/// Opaque capability token (index into a [`CapTable`] once installed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cap(u64);

impl Cap {
    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    pub const fn id(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapObject {
    Empty,
    Endpoint(usize),
}

/// Fixed-size capability table for early kernel tasks.
pub struct CapTable<const N: usize> {
    slots: [CapObject; N],
}

impl<const N: usize> CapTable<N> {
    pub const fn new() -> Self {
        Self {
            slots: [CapObject::Empty; N],
        }
    }

    pub fn install(&mut self, cap: Cap, obj: CapObject) -> Result<(), &'static str> {
        let i = cap.id() as usize;
        if i >= N {
            return Err("cap out of range");
        }
        if self.slots[i] != CapObject::Empty {
            return Err("cap slot busy");
        }
        self.slots[i] = obj;
        Ok(())
    }

    pub fn lookup(&self, cap: Cap) -> Option<CapObject> {
        let i = cap.id() as usize;
        if i >= N {
            return None;
        }
        let obj = self.slots[i];
        if obj == CapObject::Empty {
            None
        } else {
            Some(obj)
        }
    }

    pub fn occupied(&self) -> usize {
        self.slots.iter().filter(|s| **s != CapObject::Empty).count()
    }
}

/// Synchronous endpoint with a small message queue.
pub struct Endpoint<const SLOTS: usize> {
    cap: Cap,
    q: [u64; SLOTS],
    head: usize,
    tail: usize,
    len: usize,
}

impl<const SLOTS: usize> Endpoint<SLOTS> {
    pub const fn new(cap: Cap) -> Self {
        Self {
            cap,
            q: [0; SLOTS],
            head: 0,
            tail: 0,
            len: 0,
        }
    }

    pub fn cap(&self) -> Cap {
        self.cap
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn capacity(&self) -> usize {
        SLOTS
    }

    pub fn send(&mut self, msg: u64) -> Result<(), &'static str> {
        if self.len >= SLOTS {
            return Err("endpoint full");
        }
        self.q[self.tail] = msg;
        self.tail = (self.tail + 1) % SLOTS;
        self.len += 1;
        Ok(())
    }

    pub fn recv(&mut self) -> Option<u64> {
        if self.len == 0 {
            return None;
        }
        let msg = self.q[self.head];
        self.head = (self.head + 1) % SLOTS;
        self.len -= 1;
        Some(msg)
    }

    /// Block (hlt) until a message arrives or `max_ticks` elapse. Requires IRQs on.
    pub fn recv_timeout(&mut self, max_ticks: u64) -> Result<u64, &'static str> {
        let start = crate::interrupt::ticks();
        loop {
            if let Some(msg) = self.recv() {
                return Ok(msg);
            }
            if crate::interrupt::ticks().wrapping_sub(start) >= max_ticks {
                return Err("timeout");
            }
            crate::interrupt::hlt();
        }
    }
}

/// In-kernel ping (single message round-trip).
pub fn ping<const S: usize>(endpoint: &mut Endpoint<S>, token: u64) -> Result<u64, &'static str> {
    endpoint.send(token)?;
    endpoint.recv().ok_or("ping lost")
}

/// Drain-order smoke: enqueue several messages then recv them FIFO.
pub fn queue_smoke<const S: usize>(endpoint: &mut Endpoint<S>, msgs: &[u64]) -> Result<usize, &'static str> {
    for &m in msgs {
        endpoint.send(m)?;
    }
    let mut n = 0;
    for &expect in msgs {
        let got = endpoint.recv().ok_or("queue short")?;
        if got != expect {
            return Err("queue order");
        }
        n += 1;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_roundtrip() {
        let mut ep = Endpoint::<4>::new(Cap::new(1));
        assert_eq!(ping(&mut ep, 42), Ok(42));
    }

    #[test]
    fn multi_slot_fifo() {
        let mut ep = Endpoint::<4>::new(Cap::new(2));
        assert_eq!(queue_smoke(&mut ep, &[1, 2, 3]), Ok(3));
        assert!(ep.send(9).is_ok());
        assert!(ep.send(8).is_ok());
        assert!(ep.send(7).is_ok());
        assert!(ep.send(6).is_ok());
        assert_eq!(ep.send(5), Err("endpoint full"));
    }

    #[test]
    fn cap_table_install_lookup() {
        let mut table = CapTable::<8>::new();
        assert!(table
            .install(Cap::new(3), CapObject::Endpoint(0))
            .is_ok());
        assert_eq!(table.lookup(Cap::new(3)), Some(CapObject::Endpoint(0)));
        assert!(table.lookup(Cap::new(1)).is_none());
        assert_eq!(table.occupied(), 1);
    }
}
