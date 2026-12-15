//! Where the binary's path work spends a tick, counted for a debug run: the engine's search
//! (`engine.ComputePath`), what the search asked Lua of a hull's clearance, the fit of a
//! computed path, and the engine's follower. Off until a run turns it on
//! (`engine.PathTimers(true)`): while off a span costs one load and reads no clock.

use std::ffi::CStr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Instant;

/// What is timed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    /// The engine's search, whole: what it asked of Lua and the path's fit within it.
    Search,
    /// Lua asked whether a hull fits an area or crosses a link, a memo having no verdict.
    Clearance,
    /// A computed path laid where its body fits.
    Fit,
    /// The engine's follower run once on a bot.
    Follow,
}

impl Span {
    /// Every span, in the order of a reading.
    pub const ALL: [Span; 4] = [Span::Search, Span::Clearance, Span::Fit, Span::Follow];

    /// The name a reading is kept under.
    pub fn name(self) -> &'static CStr {
        match self {
            Span::Search => c"search",
            Span::Clearance => c"clearance",
            Span::Fit => c"fit",
            Span::Follow => c"follow",
        }
    }
}

/// What one span came to since it was last read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// How many times it ran.
    pub calls: u64,
    /// The time it took in all, nanoseconds.
    pub nanos: u64,
    /// Its longest run, nanoseconds.
    pub worst: u64,
}

struct Count {
    calls: AtomicU64,
    nanos: AtomicU64,
    worst: AtomicU64,
}

impl Count {
    const fn new() -> Count {
        Count {
            calls: AtomicU64::new(0),
            nanos: AtomicU64::new(0),
            worst: AtomicU64::new(0),
        }
    }
}

/// The counts of every span, and whether they are kept.
pub struct Timers {
    on: AtomicBool,
    counts: [Count; 4],
}

/// The binary's own.
pub static TIMERS: Timers = Timers::new();

impl Default for Timers {
    fn default() -> Timers {
        Timers::new()
    }
}

impl Timers {
    /// Timers that keep nothing until turned on.
    pub const fn new() -> Timers {
        Timers {
            on: AtomicBool::new(false),
            counts: [Count::new(), Count::new(), Count::new(), Count::new()],
        }
    }

    /// Keeps counts from now on, or stops.
    pub fn collect(&self, on: bool) {
        self.on.store(on, Relaxed);
    }

    /// One run of `span` that took `nanos`, counted while counts are kept.
    pub fn record(&self, span: Span, nanos: u64) {
        if !self.on.load(Relaxed) {
            return;
        }
        let count = &self.counts[span as usize];
        count.calls.fetch_add(1, Relaxed);
        count.nanos.fetch_add(nanos, Relaxed);
        count.worst.fetch_max(nanos, Relaxed);
    }

    /// Runs `work` as one run of `span`.
    pub fn time<R>(&self, span: Span, work: impl FnOnce() -> R) -> R {
        if !self.on.load(Relaxed) {
            return work();
        }
        let began = Instant::now();
        let result = work();
        self.record(span, began.elapsed().as_nanos() as u64);
        result
    }

    /// Each span's reading, in `Span::ALL`'s order, the counts begun afresh.
    pub fn take(&self) -> [Reading; 4] {
        Span::ALL.map(|span| {
            let count = &self.counts[span as usize];
            Reading {
                calls: count.calls.swap(0, Relaxed),
                nanos: count.nanos.swap(0, Relaxed),
                worst: count.worst.swap(0, Relaxed),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Reading, Span, Timers};

    #[test]
    fn test_record_keeps_nothing_while_off() {
        let timers = Timers::new();
        timers.record(Span::Search, 500);
        assert_eq!(timers.take(), [Reading::default(); 4]);
    }

    #[test]
    fn test_record_counts_each_span_its_runs_time_and_longest() {
        let timers = Timers::new();
        timers.collect(true);
        timers.record(Span::Fit, 300);
        timers.record(Span::Fit, 900);
        timers.record(Span::Follow, 40);
        let read = timers.take();
        assert_eq!(
            read[Span::Fit as usize],
            Reading {
                calls: 2,
                nanos: 1200,
                worst: 900
            }
        );
        assert_eq!(
            read[Span::Follow as usize],
            Reading {
                calls: 1,
                nanos: 40,
                worst: 40
            }
        );
        assert_eq!(read[Span::Search as usize], Reading::default());
    }

    #[test]
    fn test_take_begins_the_counts_afresh() {
        let timers = Timers::new();
        timers.collect(true);
        timers.record(Span::Search, 7);
        timers.take();
        assert_eq!(timers.take(), [Reading::default(); 4]);
    }

    #[test]
    fn test_time_runs_the_work_on_or_off_and_counts_it_once_on() {
        let timers = Timers::new();
        assert_eq!(timers.time(Span::Clearance, || 3), 3);
        timers.collect(true);
        assert_eq!(timers.time(Span::Clearance, || 4), 4);
        assert_eq!(timers.take()[Span::Clearance as usize].calls, 1);
    }

    #[test]
    fn test_all_lists_each_span_at_its_own_place() {
        for (place, span) in Span::ALL.into_iter().enumerate() {
            assert_eq!(span as usize, place);
        }
    }
}
