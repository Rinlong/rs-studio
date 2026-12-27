//! The pipelines of the engine's pipeline objects ([`super::pipelines`] has them by description).
//!
//! The engine draws with an object of its device's; what it described when it created the object was written down then
//! ([`super::device::described`]). An object's address is used again when it is gone, so the description decides: another one at the same address
//! is another pipeline.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, ID3D12CommandAllocator, ID3D12Device, ID3D12GraphicsCommandList,
};

use super::ahead::{Drawn, Wanted, may_fade};
use super::created;
use super::desc::Pipeline;
use super::fast::Map;
use super::light;
use super::pipelines::{KEPT, Made, Missing, Pipelines};
use super::slow::{self, On};

/// After so many turns what was drawn with in them is written down ([`Drawn::lately`]).
const LATELY: u32 = 120;

/// What the engine's object stands for.
pub(crate) struct Program {
    of: Pipeline,
    /// The engine's words for it.
    words: Arc<[u8]>,
    /// As drawn as a rule, and the form that leaves out pixels of each four ([`super::engine::quad_pixels`]).
    whole: Arc<Made>,
    quad: OnceLock<Arc<Made>>,
    pub(crate) samples: u32,
    pub(crate) sample_mask: u32,
    /// Which of the passes a player can leave out it is of ([`light::part_of`]).
    light: u8,
    /// What of ours follows it while rays find nothing.
    pub(crate) role: Option<super::recorder::estimate::Role>,
}

/// Result of synchronous pre-play hot-PSO hydration and optional first-bind touch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PrewarmStats {
    pub total: usize,
    pub hydrated: usize,
    pub touched: usize,
    pub failed: usize,
    pub timed_out: bool,
    pub elapsed_ms: u64,
    pub touch_ms: u64,
}

struct HurryGuard<'a>(&'a Pipelines);

impl Drop for HurryGuard<'_> {
    fn drop(&mut self) {
        self.0.hurry(false);
    }
}
/// The words the engine described an object with.
pub(crate) type Describe = Box<dyn Fn(usize) -> Option<Arc<[u8]>> + Send + Sync>;

type Known = (Arc<[u8]>, Option<Arc<Program>>);

pub(crate) struct Programs {
    pub(crate) pipelines: Pipelines,
    describe: Describe,
    by_object: RwLock<Map<usize, Known>>,
    /// Compute programs in another form than the engine's own, by hash and form ([`super::raw`], [`super::raw_shadows`]).
    seconds: Map<(u64, u8), (Pipeline, Arc<Made>)>,
    /// Draws wait this long for a pipeline that is not made yet; then they are left out.
    wait: Duration,
    /// The list of what is drawn with, for the next start.
    drawn: Option<Drawn>,
    pub(crate) counts: Counts,
    failed: Mutex<Vec<String>>,
}

#[derive(Default)]
pub(crate) struct Counts {
    objects: AtomicU64,
    /// Objects nobody described, or whose description says something new.
    unknown: AtomicU64,
    /// Draws and dispatches left out because their pipeline was not there yet, and because there never will be one.
    pub(crate) late: AtomicU64,
    pub(crate) without: AtomicU64,
    waited_us: AtomicU64,
    /// Threads whose draw waits now.
    standing: AtomicU64,
}

impl Program {
    /// Its programs' hashes: compute, vertex, pixel.
    pub(super) fn hashes(&self) -> [Option<u64>; 3] {
        [self.of.compute, self.of.vertex, self.of.pixel]
    }

    /// Its mesh program's hash.
    pub(super) fn mesh(&self) -> Option<u64> {
        self.of.mesh
    }

    /// Whether that is its pipeline as it is drawn as a rule.
    pub(super) fn is_usual(&self, made: &Made) -> bool {
        std::ptr::eq(&*self.whole, made)
    }

    /// Its programs' hashes, for people.
    pub(crate) fn names(&self) -> String {
        let of = &self.of;
        let mut names: Vec<String> = Vec::new();
        for (stage, hash) in [("cs", of.compute), ("ms", of.mesh), ("vs", of.vertex), ("ps", of.pixel)] {
            names.extend(hash.map(|h| format!("{stage}={h:016x}")));
        }
        names.join(" ")
    }
}

impl Programs {
    pub(crate) fn new(pipelines: Pipelines, describe: Describe, wait: Duration) -> Programs {
        Programs { pipelines, describe, by_object: RwLock::default(), seconds: Map::default(), wait, drawn: None, counts: Counts::default(), failed: Mutex::default() }
    }

    /// Writes down from now on what is drawn with.
    pub(crate) fn noted_in(self, drawn: Option<Drawn>) -> Programs {
        Programs { drawn, ..self }
    }

    /// Has these compute programs in these forms besides, by hash and form: they are made from here on.
    pub(crate) fn with_seconds(mut self, all: &[(u64, u8)]) -> Programs {
        self.seconds = all
            .iter()
            .map(|&(hash, form)| {
                let of = Pipeline::compute(hash, form);
                let made = self.pipelines.prepare(&of, false);
                ((hash, form), (of, made))
            })
            .collect();
        self
    }

    /// The pipeline of one of those, if it is there now. (Nobody waits for it: there is the usual form.)
    pub(super) fn second(&self, hash: u64, form: u8) -> Option<&Arc<Made>> {
        let (of, made) = self.seconds.get(&(hash, form))?;
        if self.pipelines.want(made) {
            return Some(made);
        }
        match made.failed() {
            Some(why) => self.say(why),
            // (It may have gone because nobody wanted it for long.)
            None => drop(self.pipelines.get(of, false)),
        }
        None
    }

    /// The pipeline of a draw with the title's own programs where the usual ones are ours, if it is there now ([`super::recorder::prove`]).
    pub(super) fn titles(&self, p: &Program) -> Option<Arc<Made>> {
        let made = self.pipelines.get(&Pipeline { form: super::pack::TITLES, ..p.of.clone() }, false);
        if let Some(why) = made.failed() {
            self.say(why);
        }
        self.pipelines.want(&made).then_some(made)
    }

    /// Makes what was drawn with in earlier runs, the first of `before` first, and leaves room for what is new. (Behind what a draw waits for.)
    /// `there`: so many were asked for this way already. Returned: how many are now.
    pub(crate) fn ahead(&self, before: &[Wanted], there: usize) -> usize {
        let room = (self.pipelines.most() * 3 / 4).saturating_sub(there);
        before.iter().take(room).for_each(|(of, quad)| drop(self.pipelines.prepare(of, *quad)));
        there + before.len().min(room)
    }

    /// Synchronously hydrates the hot pipelines (`before` + `often`, capped to 75% of `most`) plus all
    /// secondary compute pipelines (`seconds`) at full worker concurrency (`hurry(true)`) BEFORE gameplay
    /// opens, and optionally touches each hydrated `ID3D12PipelineState` once on a throwaway unexecuted
    /// DIRECT command list so the GPU driver completes lazy first-bind finalization before frame 1.
    pub(crate) fn prewarm_before_play(
        &self,
        device: &ID3D12Device,
        hot: &[Wanted],
        disk_only: bool,
        touch: bool,
        timeout: Duration,
        mut on_progress: impl FnMut(usize, usize),
    ) -> PrewarmStats {
        let began = Instant::now();
        let room = self.pipelines.most() * 3 / 4;
        let mut targets: Vec<Arc<Made>> = Vec::with_capacity(self.seconds.len() + hot.len().min(room));
        for (_, made) in self.seconds.values() {
            targets.push(made.clone());
        }
        let mut added = 0usize;
        for (of, quad) in hot {
            if added >= room {
                break;
            }
            if disk_only && !self.pipelines.missing(of, *quad).is_ok_and(|m| m == Missing::Nothing) {
                continue;
            }
            targets.push(self.pipelines.prepare(of, *quad));
            added += 1;
        }
        let total = targets.len();
        if total == 0 {
            return PrewarmStats::default();
        }
        on_progress(0, total);
        let (mut hydrated, mut failed, mut timed_out) = (0usize, 0usize, false);
        let mut last_report = Instant::now();
        {
            self.pipelines.hurry(true);
            let _guard = HurryGuard(&self.pipelines);
            for (idx, made) in targets.iter().enumerate() {
                let Some(remaining) = timeout.checked_sub(began.elapsed()) else {
                    timed_out = true;
                    break;
                };
                if made.wait(remaining).is_some() {
                    hydrated += 1;
                } else if made.failed().is_some() {
                    failed += 1;
                } else if began.elapsed() >= timeout {
                    timed_out = true;
                    break;
                }
                if idx + 1 == total || last_report.elapsed() >= Duration::from_millis(120) {
                    last_report = Instant::now();
                    on_progress(idx + 1, total);
                }
            }
        }
        let mut touched = 0usize;
        let touch_began = Instant::now();
        if touch && hydrated > 0 {
            if let Some(count) = touch_pipeline_states(device, &targets, PREWARM_TOUCH_LIMIT) {
                touched = count;
            }
        }
        let touch_ms = if touch && hydrated > 0 { touch_began.elapsed().as_millis() as u64 } else { 0 };
        PrewarmStats {
            total,
            hydrated,
            touched,
            failed,
            timed_out,
            elapsed_ms: began.elapsed().as_millis() as u64,
            touch_ms,
        }
    }

    /// The engine has just created what no list knows ([`super::met`]): made now, not when a draw stands still for it.
    pub(crate) fn soon(&self, of: &Pipeline) {
        drop(self.pipelines.prepare(of, false));
        if self.pipelines.most() > KEPT && may_fade(of) {
            drop(self.pipelines.prepare(of, true));
        }
        let named = [("compute", of.compute), ("mesh", of.mesh), ("vertex", of.vertex), ("pixel", of.pixel)];
        let named: Vec<_> = named.iter().filter_map(|(stage, hash)| hash.map(|h| format!("{stage} {h:016x}"))).collect();
        tracing::info!("PC renderer: a pipeline no list has is made as soon as it was created: {}", named.join(" with "));
    }

    /// Compiles those of `all` that are not kept on disk yet, on as many threads as there are, and returns when they are there: how many that were. The
    /// engine wants its compute programs one after the other while it enters the world, and stands still for each: with nothing prepared before play
    /// that took minutes, three seconds for each large one, on one thread.
    pub(crate) fn at_once(&self, all: &[Pipeline]) -> usize {
        let missing = |of: &&Pipeline| self.pipelines.missing(of, false).is_ok_and(|m| m != Missing::Nothing);
        let mut some: Vec<&Pipeline> = all.iter().filter(missing).collect();
        if some.is_empty() {
            return 0;
        }
        // (The largest first, or the last of them would keep everybody waiting for one thread.)
        some.sort_by_cached_key(|of| std::cmp::Reverse(self.pipelines.work(of)));
        self.pipelines.hurry(true);
        let made: Vec<_> = some.iter().map(|of| self.pipelines.prepare(of, false)).collect();
        made.iter().for_each(|m| _ = m.wait(Duration::from_secs(600)));
        self.pipelines.hurry(false);
        made.len()
    }

    /// Has the driver compile what is in this PC's own list ([`super::met`]) and not kept yet: some pipelines more after each run. How many that were.
    pub(crate) fn keep(&self, all: &[Pipeline]) -> usize {
        all.iter().filter(|of| self.pipelines.keep(of, false) == Ok(true)).count()
    }

    /// A turn of the pipelines is over ([`Pipelines::turn`]). Now and then it is written down what was drawn with lately.
    ///
    /// # Safety
    /// As there.
    pub(crate) unsafe fn turn(&self, through: &dyn Fn(Instant) -> bool) {
        // SAFETY: the caller's.
        let now = unsafe { self.pipelines.turn(through) };
        if now.is_multiple_of(LATELY)
            && let Some(d) = &self.drawn
        {
            d.lately(&self.pipelines.wanted_since(now - LATELY));
        }
    }

    fn note(&self, of: &Pipeline, quad: bool, words: &[u8]) {
        if let Some(d) = &self.drawn {
            d.note(of, quad, words);
        }
    }

    /// What an API object of the engine's draws with. `None`: nobody knows it.
    pub(crate) fn of(&self, object: usize) -> Option<Arc<Program>> {
        let words = (self.describe)(object)?;
        if let Some((w, p)) = self.by_object.read().unwrap_or_else(|e| e.into_inner()).get(&object)
            && Arc::ptr_eq(w, &words)
        {
            return p.clone();
        }
        let program = match created::pipeline(&words) {
            Ok(of) => {
                let whole = self.pipelines.get(&of, false);
                // What is drawn whole now fades sooner or later: its form for that is there by then, and nobody waits for it. (On a PC with memory enough:
                // there are two states of it then.)
                if self.pipelines.most() > KEPT && may_fade(&of) {
                    let _ = self.pipelines.prepare(&of, true);
                }
                self.note(&of, false, &words);
                let (samples, sample_mask) = of.graphics.as_ref().map_or((1, 1), |g| (g.samples.Count.max(1), g.sample_mask));
                self.counts.objects.fetch_add(1, Relaxed);
                let light = light::part_of(&of);
                Some(Arc::new(Program { light, role: super::recorder::estimate::role_of(&of), of, words: words.clone(), whole, quad: OnceLock::new(), samples, sample_mask }))
            }
            Err(why) => {
                self.counts.unknown.fetch_add(1, Relaxed);
                self.say(&format!("a pipeline's description: {why}"));
                None
            }
        };
        self.by_object.write().unwrap_or_else(|e| e.into_inner()).insert(object, (words, program.clone()));
        program
    }

    /// The pipeline to draw with now. `None`: not yet, or never (counted), or the player wants none of it.
    pub(crate) fn ready<'a>(&self, p: &'a Program, quad: bool) -> Option<&'a Arc<Made>> {
        if light::left_out(p.light) {
            return None;
        }
        let with_mask = || {
            self.note(&p.of, true, &p.words);
            self.pipelines.get(&p.of, true)
        };
        let made = if quad { p.quad.get_or_init(with_mask) } else { &p.whole };
        if self.pipelines.want(made) {
            return Some(made);
        }
        if let Some(why) = made.failed() {
            self.counts.without.fetch_add(1, Relaxed);
            self.say(why);
            return None;
        }
        // (It may only have been asked for ahead of its time, or its state went because nobody wanted it for long: now it is wanted.)
        let _ = self.pipelines.get(&p.of, quad);
        let began = Instant::now();
        self.counts.standing.fetch_add(1, Relaxed);
        let there = !self.wait.is_zero() && made.wait(self.wait).is_some();
        self.counts.standing.fetch_sub(1, Relaxed);
        self.counts.waited_us.fetch_add(began.elapsed().as_micros() as u64, Relaxed);
        slow::spent(On::Programs, began.elapsed());
        if !there {
            self.counts.late.fetch_add(1, Relaxed);
        }
        there.then_some(made)
    }

    fn say(&self, why: &str) {
        let mut f = self.failed.lock().unwrap_or_else(|e| e.into_inner());
        if f.len() < 40 && !f.iter().any(|w| w == why) {
            tracing::warn!(why, "PC renderer: a pipeline that will not draw");
            f.push(why.to_owned());
        }
    }

    pub(crate) fn waiting(&self) -> u64 {
        self.pipelines.stats().waiting
    }

    /// F9 subtracts those being made from the outstanding count to get the queue.
    pub(super) fn pipelines_are(&self) -> [u64; 3] {
        self.pipelines.stats().for_panel()
    }

    /// How draws wait, for the player ([`crate::panels::building`]).
    pub(super) fn waits(&self) -> crate::panels::building::Counts {
        let s = self.pipelines.stats();
        let [standing, waited] = [&self.counts.standing, &self.counts.waited_us].map(|n| n.load(Relaxed));
        crate::panels::building::Counts { standing, waited, compiled: s.made.saturating_sub(s.from_disk), loaded: s.from_disk }
    }

    /// Draws left out until their pipeline was there, and pipelines made.
    pub(super) fn late(&self) -> u64 {
        self.counts.late.load(Relaxed)
    }

    pub(super) fn made(&self) -> u64 {
        self.pipelines.stats().made
    }

    pub(crate) fn line(&self) -> String {
        let (c, s) = (&self.counts, self.pipelines.stats());
        let n = |v: &AtomicU64| v.load(Relaxed);
        format!(
            "pipelines: {} objects of the engine's ({} not understood), {} made in {:.0} ms of threads (longest {:.0} ms), {} of them from disk in {:.0} ms, {} gone again ({} \
             may stay), {} waiting, {} failed; \
             {} draws left out until theirs is there, {} for good; waited {} ms; {} root signatures; {}; {} drawn with so far, in all runs; {} begun ahead and then waited for; {}",
            n(&c.objects),
            n(&c.unknown),
            s.made,
            s.milliseconds,
            s.longest_milliseconds,
            s.from_disk,
            s.from_disk_milliseconds,
            s.gone,
            self.pipelines.most(),
            s.waiting,
            s.failed,
            n(&c.late),
            n(&c.without),
            n(&c.waited_us) / 1000,
            s.signatures,
            self.pipelines.kept(),
            self.drawn.as_ref().map_or(0, Drawn::len),
            s.raised,
            super::meshtrim::line(),
        )
    }
}

/// Maximum hydrated PSOs touched via `SetPipelineState` before Frame 1.
/// Keeps driver lazy first-bind finalization bounded so large shader caches do not pin excessive VRAM.
pub(crate) const PREWARM_TOUCH_LIMIT: usize = 1_500;

/// Records `SetPipelineState` once per hydrated `Made` on a throwaway unexecuted DIRECT command list.
/// Never submits to any queue; lets NVIDIA/AMD drivers perform lazy first-bind finalization cleanly
/// on one thread before gameplay frame 1 begins.
fn touch_pipeline_states(device: &ID3D12Device, targets: &[Arc<Made>], max_touch: usize) -> Option<usize> {
    if max_touch == 0 {
        return Some(0);
    }
    // SAFETY: standard D3D12 creation on a valid device; the list is closed and dropped without submission.
    unsafe {
        let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).ok()?;
        let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).ok()?;
        let mut touched = 0usize;
        for made in targets {
            if touched >= max_touch {
                break;
            }
            if made.set(&list) {
                touched += 1;
            }
        }
        let _ = list.Close();
        Some(touched)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::bindings::tests::{COMPUTE, Data};
    use crate::render::compiled::{self, Compiled};
    use crate::render::compiled::tests::folder as test_folder;
    use crate::render::pack::tests::pack as pack_of;
    use crate::render::pipelines::tests::compiled as compile_hlsl;
    use crate::render::testgpu::Gpu;

    #[test]
    fn prewarm_hydrates_and_touches_cached_pipelines_cleanly() {
        let Some(gpu) = Gpu::get() else { return };
        let source = |n: u32| format!("[numthreads({n}, 1, 1)] void main() {{}}");
        let Some(codes) = (1..=8).map(|n| compile_hlsl("cs_6_0", &source(n))).collect::<Option<Vec<_>>>() else { return };
        let programs_data: Vec<_> = codes.into_iter().zip(1u64..).map(|(code, hash)| (hash, 3, 0, Data::of(COMPUTE).written(), code)).collect();
        let pack = Arc::new(pack_of("prewarm", &programs_data));
        let folder = test_folder("prewarm");
        let kept = Compiled::open(&folder, compiled::card(&gpu.device).unwrap()).unwrap();
        let prep = Pipelines::with(&gpu.device, pack.clone(), 0, Some(kept)).unwrap();
        for hash in 1..=8 {
            prep.keep(&Pipeline::compute(hash, 0), false).unwrap();
        }
        drop(prep);

        let kept = Compiled::open(&folder, compiled::card(&gpu.device).unwrap()).unwrap();
        let pipelines = Pipelines::with(&gpu.device, pack, 4, Some(kept)).unwrap();
        let programs = Programs::new(pipelines, Box::new(|_| None), Duration::from_secs(10));
        let hot: Vec<Wanted> = (1..=8).map(|h| (Pipeline::compute(h, 0), false)).collect();
        let mut progress_calls = 0usize;
        let stats = programs.prewarm_before_play(&gpu.device, &hot, true, true, Duration::from_secs(30), |_, _| {
            progress_calls += 1;
        });
        assert_eq!((stats.total, stats.hydrated, stats.touched, stats.failed, stats.timed_out), (8, 8, 8, 0, false));
        assert!(progress_calls >= 2);
        assert_eq!(gpu.complaints(), Vec::<String>::new());
        drop(programs);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
