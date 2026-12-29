//! Off-thread destruction for owners the renderer is already free to drop.
//! The producer still decides when all CPU borrows and GPU work are over.
//! Adapted from Tequila 0.8.2 (`mod_reaper.rs`, from VK v0.9.2 GPL-3.0-or-later).
//! Rollback: `LARP_PC_DEFER_DROP=0` disables off-thread COM release.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, Weak};
use std::thread::{self, JoinHandle};
use windows::Win32::Graphics::Direct3D12::ID3D12Resource;

const BATCHES: usize = 128;
const BYTES: u64 = 256 << 20;

static OFFLOADED_BATCHES: AtomicU64 = AtomicU64::new(0);
static OFFLOADED_BYTES: AtomicU64 = AtomicU64::new(0);
static SYNC_FALLBACKS: AtomicU64 = AtomicU64::new(0);
static PEAK_BACKLOG_BYTES: AtomicU64 = AtomicU64::new(0);

struct Batch {
    owner: Owner,
    bytes: u64,
}

enum Owner {
    Buffers(Vec<ID3D12Resource>),
    Other(Box<dyn Send>),
}

#[derive(Default)]
struct Backlog {
    waiting: VecDeque<Batch>,
    bytes: u64,
    sent: u64,
    done: u64,
    closed: bool,
}

impl Backlog {
    fn full(&self, bytes: u64) -> bool {
        self.closed || self.sent - self.done >= BATCHES as u64 || self.bytes > BYTES || bytes > BYTES - self.bytes
    }

    fn push(&mut self, owner: Owner, bytes: u64) {
        self.waiting.push_back(Batch { owner, bytes });
        self.bytes += bytes;
        self.sent += 1;
        OFFLOADED_BATCHES.fetch_add(1, Relaxed);
        OFFLOADED_BYTES.fetch_add(bytes, Relaxed);
        let mut peak = PEAK_BACKLOG_BYTES.load(Relaxed);
        while self.bytes > peak {
            match PEAK_BACKLOG_BYTES.compare_exchange_weak(peak, self.bytes, Relaxed, Relaxed) {
                Ok(_) => break,
                Err(cur) => peak = cur,
            }
        }
    }
}

#[derive(Default)]
struct Queue {
    backlog: Mutex<Backlog>,
    wake: Condvar,
    drained: Condvar,
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, Backlog> {
        self.backlog.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn run(&self) {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
        // SAFETY: changes only this worker's priority.
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
        let mut q = self.lock();
        loop {
            let Some(batch) = q.waiting.pop_front() else {
                if q.closed {
                    return;
                }
                q = self.wake.wait(q).unwrap_or_else(|e| e.into_inner());
                continue;
            };
            drop(q);
            // Driver destruction and its callbacks must never run under our lock.
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match batch.owner {
                Owner::Buffers(buffers) => drop(buffers),
                Owner::Other(other) => drop(other),
            }))
            .is_err()
            {
                tracing::warn!("PC renderer: a D3D12 release panicked");
            }
            q = self.lock();
            q.bytes = q.bytes.saturating_sub(batch.bytes);
            q.done += 1;
            self.drained.notify_all();
        }
    }
}

/// The worker owns only its queue. The last renderer owner closes it and
/// joins the thread, even when there are still batches in flight.
pub(super) struct Reaper {
    queue: Arc<Queue>,
    worker: Option<JoinHandle<()>>,
}

impl Reaper {
    pub(super) fn enabled() -> bool {
        static ON: OnceLock<bool> = OnceLock::new();
        *ON.get_or_init(|| {
            !std::env::var("LARP_PC_DEFER_DROP")
                .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
        })
    }

    pub(super) fn shared() -> Option<Arc<Self>> {
        static CURRENT: Mutex<Weak<Reaper>> = Mutex::new(Weak::new());
        if !Self::enabled() {
            return None;
        }
        let mut current = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(live) = current.upgrade() {
            return Some(live);
        }
        let live = Arc::new(Self::start()?);
        *current = Arc::downgrade(&live);
        Some(live)
    }

    fn start() -> Option<Self> {
        let queue = Arc::<Queue>::default();
        let run = queue.clone();
        let worker = thread::Builder::new()
            .name("pc-d3d12-drop".into())
            .spawn(move || run.run())
            .inspect_err(|why| tracing::warn!(%why, "PC renderer: cannot start the D3D12 release thread"))
            .ok()?;
        Some(Self { queue, worker: Some(worker) })
    }

    /// No waiting for space. Both limits include the batch being destroyed.
    /// A busy worker returns ownership so a frame can retry on its next sweep.
    pub(super) fn offer<T: Send + 'static>(&self, owner: T, bytes: u64) -> Result<(), T> {
        let mut q = self.queue.lock();
        if q.full(bytes) {
            SYNC_FALLBACKS.fetch_add(1, Relaxed);
            return Err(owner);
        }
        q.push(Owner::Other(Box::new(owner)), bytes);
        drop(q);
        self.queue.wake.notify_one();
        Ok(())
    }

    /// Only committed scratch buffers. Return any refused ownership.
    pub(super) fn buffers(&self, buffers: Vec<ID3D12Resource>) -> Vec<ID3D12Resource> {
        // SAFETY: all inputs are live buffers, whose Width is in bytes.
        let size = |buffer: &ID3D12Resource| unsafe { buffer.GetDesc().Width };
        let bytes = buffers.iter().map(size).sum::<u64>();
        if bytes <= BYTES {
            let mut q = self.queue.lock();
            if !q.full(bytes) {
                q.push(Owner::Buffers(buffers), bytes);
                drop(q);
                self.queue.wake.notify_one();
                return Vec::new();
            }
            SYNC_FALLBACKS.fetch_add(1, Relaxed);
            return buffers;
        }
        let mut back = Vec::new();
        for buffer in buffers {
            let bytes = size(&buffer);
            if let Err(mut refused) = self.offer_buffers(vec![buffer], bytes) {
                SYNC_FALLBACKS.fetch_add(1, Relaxed);
                back.append(&mut refused);
            }
        }
        back
    }

    fn offer_buffers(&self, mut buffers: Vec<ID3D12Resource>, bytes: u64) -> Result<(), Vec<ID3D12Resource>> {
        let mut q = self.queue.lock();
        if !q.closed
            && bytes <= BYTES.saturating_sub(q.bytes)
            && let Some(Batch { owner: Owner::Buffers(last), bytes: size }) = q.waiting.back_mut()
            && last.len() + buffers.len() <= 256
        {
            last.append(&mut buffers);
            *size += bytes;
            q.bytes += bytes;
            OFFLOADED_BYTES.fetch_add(bytes, Relaxed);
            return Ok(());
        }
        let exclusive = !q.closed && q.sent == q.done && buffers.len() == 1;
        if q.full(bytes) && !exclusive {
            return Err(buffers);
        }
        q.push(Owner::Buffers(buffers), bytes);
        drop(q);
        self.queue.wake.notify_one();
        Ok(())
    }

    /// Teardown / device-reset barrier. Waits until all queued batches complete.
    pub(super) fn flush(&self) {
        if self.worker.as_ref().is_some_and(|w| w.thread().id() == thread::current().id()) {
            return;
        }
        let mut q = self.queue.lock();
        let end = q.sent;
        while q.done < end {
            q = self.queue.drained.wait(q).unwrap_or_else(|e| e.into_inner());
        }
    }

    pub(super) fn flush_shared() {
        if let Some(reaper) = Self::shared() {
            reaper.flush();
        }
    }

    pub(super) fn stats_line() -> String {
        if !Self::enabled() {
            return "reaper: off".into();
        }
        format!(
            "reaper: batches={} bytes={}MiB fallbacks={} peak={}MiB",
            OFFLOADED_BATCHES.load(Relaxed),
            OFFLOADED_BYTES.load(Relaxed) >> 20,
            SYNC_FALLBACKS.load(Relaxed),
            PEAK_BACKLOG_BYTES.load(Relaxed) >> 20
        )
    }
}

impl Drop for Reaper {
    fn drop(&mut self) {
        self.queue.lock().closed = true;
        self.queue.wake.notify_one();
        if let Some(worker) = self.worker.take()
            && worker.thread().id() != thread::current().id()
            && worker.join().is_err()
        {
            tracing::warn!("PC renderer: the D3D12 release thread panicked");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::thread::ThreadId;
    use std::time::Duration;

    #[derive(Debug)]
    struct Probe(usize, Sender<(usize, ThreadId)>, Option<Receiver<()>>);
    impl Drop for Probe {
        fn drop(&mut self) {
            let _ = self.1.send((self.0, thread::current().id()));
            if let Some(wait) = self.2.take() {
                let _ = wait.recv_timeout(Duration::from_secs(5));
            }
        }
    }

    #[test]
    fn offer_runs_off_thread_and_flush_waits() {
        let reaper = Arc::new(Reaper::start().unwrap());
        let (tx, rx) = channel();
        let (gate_tx, gate_rx) = channel();
        reaper.offer(Probe(1, tx.clone(), Some(gate_rx)), 1024).unwrap();
        let (id, tid) = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(id, 1);
        assert_ne!(tid, thread::current().id());
        gate_tx.send(()).unwrap();
        reaper.flush();
    }

    #[test]
    fn full_queue_returns_ownership_synchronously() {
        let reaper = Arc::new(Reaper::start().unwrap());
        let (tx, rx) = channel();
        let (gate_tx, gate_rx) = channel();
        reaper.offer(Probe(1, tx.clone(), Some(gate_rx)), BYTES).unwrap();
        let _ = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let refused = reaper.offer(Probe(2, tx, None), 1);
        assert!(refused.is_err());
        gate_tx.send(()).unwrap();
        reaper.flush();
    }
}
