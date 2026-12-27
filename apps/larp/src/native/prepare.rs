//! The pipelines made before play: the game's program once more, told to compile everything it lacks and to end (`LARP_PC_RENDER_COMPILE`;
//! `native/docs/PC_RENDER.md`, "Pipelines before play"). It has to be that program at that path, for Windows keeps half of the work for the path alone.
//!
//! How far it is stands in a page of memory it shares with the process that started it ([`Sheet`]), here with `tequila native-prepare`, which prints
//! it for the window. Whoever ends that, ends the compiling: what is made is kept, and the next time goes on there.
//!
//! **Behind the game and not beside it**: the files of what is kept have one writer, so a game that runs beside the compiling would keep nothing. After
//! "Play now", and after a first session that had no list of pipelines yet (before that one only what needs no list is made), `tequila native-later` therefore waits until the game is closed, goes on at idle priority without a window, and gives way to the next
//! start ([`stop_later`]). From Darner's `native/prepare.rs` (GPL-3.0-or-later).

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile,
};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};

use super::window::{PIPELINES, STEPS_DONE, step_line};

/// Says for which card, driver, runtime and programs everything was made.
const DONE: &str = "prepared.txt";
/// Held open by the process that makes the rest behind the game, and the file that asks it to stop.
const LOCK: &str = "preparing.lock";
const STOP: &str = "preparing.stop";
/// The lists of the engine's pipelines in the cache: what the native program saw it create, and the classic version.
const LISTS: [&str; 2] = ["pipelines/pc/created.bin", "pipelines/created-pipelines.bin"];
/// What they grow by in a session that met something new here and there; the program itself sees to that much (some 600 bytes a pipeline).
pub(super) const LITTLE: u64 = 512 << 10;
/// What it takes on the cache's disk.
const ROOM: u64 = 3 << 30;
/// Ended normally, and something is still missing.
const NOT_ALL: i32 = 3;
/// How long the compiler has to end what it has begun; and until the first number comes, how long nothing may be heard (`native/`'s `prepare.rs`).
const PATIENCE: Duration = Duration::from_secs(12);
const SILENT: Duration = Duration::from_secs(120);
const LOOK: Duration = Duration::from_millis(200);

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const IDLE_PRIORITY_CLASS: u32 = 0x40;

/// What the pipelines are made for.
fn name(card: &str, folder: &Path) -> String {
    let file = |name: &str| {
        let is = std::fs::metadata(folder.join(name)).ok();
        let time = is.as_ref().and_then(|m| m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_nanos());
        format!("{} {time}", is.map_or(0, |m| m.len()))
    };
    let of = ["v2", card, &folder.to_string_lossy(), &file("render.pack"), &file("render.pipelines"), &file("D3D12/D3D12Core.dll")].join("\n");
    blake3::hash(of.as_bytes()).to_hex().to_string()
}

/// One round of compiling.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Job {
    pub(super) program: PathBuf,
    /// 1: all of the processor's threads but two.
    pub(super) threads: usize,
    pub(super) log: Option<PathBuf>,
    /// The card and its driver ([`super::card`]).
    pub(super) card: String,
    pub(super) cache: PathBuf,
}

/// Thread count for a pipeline-compilation attempt: caps automatic high-core
/// counts at 16 so NVIDIA's `nvgpucomp64.dll` does not exhaust stack/heap on
/// 24-32 thread CPUs, and steps down on retry after a compiler crash (e.g. 0xc0000409).
fn effective_threads(requested: usize, attempt: u32) -> usize {
    let base = if requested <= 1 {
        std::thread::available_parallelism()
            .map_or(8, usize::from)
            .saturating_sub(2)
            .clamp(2, 16)
    } else {
        requested
    };
    match attempt {
        0 => base,
        1 => (base / 2).clamp(2, 10),
        _ => base.min(4).max(2),
    }
}

/// Maximum retries when the pipeline-compiler child crashes mid-batch (e.g. NVIDIA `0xc0000409`).
const COMPILE_ATTEMPTS: u32 = 4;

impl Job {
    fn folder(&self) -> &Path {
        self.program.parent().unwrap_or(Path::new("."))
    }

    /// `tequila <what>` with this job. The other half is [`Self::read`].
    pub(super) fn command(&self, what: &str) -> Result<Command> {
        let mut other = Command::new(std::env::current_exe()?);
        other.arg(what).arg(&self.program).arg(self.threads.to_string()).arg(self.log.as_deref().unwrap_or(Path::new("-"))).arg(&self.card).arg(&self.cache);
        Ok(other)
    }

    pub(super) fn read(given: &[PathBuf]) -> Result<Job> {
        let [program, threads, log, card, cache] = given else { bail!("not such a job: {given:?}") };
        Ok(Job {
            program: program.clone(),
            threads: threads.to_string_lossy().parse().context("the number of threads")?,
            log: (log != Path::new("-")).then(|| log.clone()),
            card: card.to_string_lossy().into_owned(),
            cache: cache.clone(),
        })
    }

    fn lists(&self) -> impl Iterator<Item = u64> {
        let all = [self.folder().join(super::making::LIST)].into_iter().chain(LISTS.map(|list| self.cache.join(list)));
        all.map(|list| std::fs::metadata(list).map_or(0, |m| m.len()))
    }

    /// Whether anybody knows what the engine creates. (A list begins with eight bytes that say what it is.)
    pub(super) fn has_list(&self) -> bool {
        self.lists().any(|bytes| bytes > 8)
    }

    /// (Somebody may have emptied the cache since. The game's program looks closer by itself.)
    pub(super) fn is_done(&self) -> bool {
        let note = std::fs::read_to_string(self.folder().join(DONE)).unwrap_or_default();
        let known = note.trim().split_once(' ').filter(|(of, _)| *of == name(&self.card, self.folder())).and_then(|(_, bytes)| bytes.parse::<u64>().ok());
        known.is_some_and(|bytes| self.lists().sum::<u64>() <= bytes + LITTLE)
            && std::fs::metadata(self.cache.join("pipelines/pc/pipelines.list")).is_ok_and(|list| list.len() > 0)
    }

    pub(super) fn no_room(&self) -> Option<String> {
        std::fs::create_dir_all(&self.cache).ok()?;
        super::room_for(&self.cache, ROOM, "them").err().map(|why| why.to_string())
    }

    /// `tequila native-prepare`. Without a list of pipelines it has done its work when what needs none is made (`native/`'s `prepare.rs`); that is not
    /// everything, so nothing is written down of it.
    pub(super) fn before_play(&self) -> Result<i32> {
        let (first, last) = (!self.has_list(), std::cell::Cell::new(Far::default()));
        let whole = self.compile(0, &|far| {
            last.set(far);
            let Far { missing, made, work, done, .. } = far;
            println!("{}", step_line(1, 1, PIPELINES, (done.into(), work.into()), (missing > 0).then_some((made.into(), missing.into()))));
            true
        })?;
        let over = whole || first && last.get().all_made();
        if over {
            println!("{STEPS_DONE}");
        }
        Ok(if over { 0 } else { NOT_ALL })
    }

    /// `tequila native-later`.
    pub(super) fn behind_the_game(&self) -> Result<i32> {
        // (Another one waits already.)
        let Some(_lock) = held(&self.folder().join(LOCK)) else { return Ok(0) };
        let stop = self.folder().join(STOP);
        let _ = std::fs::remove_file(&stop);
        // The game may start itself again: it is closed when nothing has run for a while.
        let mut closed = None::<Instant>;
        while closed.is_none_or(|since| since.elapsed() < Duration::from_secs(10)) {
            if stop.exists() {
                return Ok(0);
            }
            closed = if super::runs(&self.program) { None } else { closed.or_else(|| Some(Instant::now())) };
            std::thread::sleep(Duration::from_secs(1));
        }
        // (`LARP_GAME_DIR`: as the game's program was given it.)
        let game = PathBuf::from(std::env::var_os("LARP_GAME_DIR").unwrap_or_default()).join(super::GAME);
        super::make_list(self.folder(), &game, &super::list::lists_in(&self.cache.join("pipelines")));
        if !self.has_list() || self.no_room().is_some() {
            return Ok(NOT_ALL);
        }
        Ok(if self.compile(IDLE_PRIORITY_CLASS, &|_| !stop.exists())? { 0 } else { NOT_ALL })
    }

    /// Has everything compiled that is missing; whether nothing is, afterwards, which is written down then.
    /// Automatically retries with fewer worker threads if the driver compiler crashes mid-batch
    /// (e.g. `0xc0000409` in `nvgpucomp64.dll`), resuming from pipelines already saved on disk.
    fn compile(&self, priority: u32, look: &dyn Fn(Far) -> bool) -> Result<bool> {
        let of = format!("{} {}", name(&self.card, self.folder()), self.lists().sum::<u64>());
        let mut last_err = None;
        for attempt in 0..COMPILE_ATTEMPTS {
            let workers = effective_threads(self.threads, attempt);
            let mut other = Command::new(&self.program);
            other.current_dir(self.folder()).env("LARP_PC_RENDER_COMPILE", workers.to_string());
            match &self.log {
                Some(log) => other.env("LARP_LOG_FILE", log),
                None => other.env_remove("LARP_LOG_FILE"),
            };
            other.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW | priority);
            let stopped = std::cell::Cell::new(false);
            let wrapped = |far: Far| {
                let keep_going = look(far);
                if !keep_going {
                    stopped.set(true);
                }
                keep_going
            };
            match with_sheet(other, &wrapped) {
                Ok(whole) => {
                    if whole {
                        super::put(&self.folder().join(DONE), of.as_bytes())?;
                    }
                    return Ok(whole);
                }
                Err(why) => {
                    if stopped.get() || attempt + 1 >= COMPILE_ATTEMPTS {
                        return Err(why);
                    }
                    let next_workers = effective_threads(self.threads, attempt + 1);
                    println!(
                        "native         pipeline compiler crashed ({why:#}); retrying ({}/{}) with {next_workers} threads from saved progress",
                        attempt + 1,
                        COMPILE_ATTEMPTS - 1
                    );
                    last_err = Some(why);
                    std::thread::sleep(Duration::from_millis(600));
                }
            }
        }
        Err(last_err.expect("at least one attempt ran"))
    }
}

/// Without a window, and with a life of its own.
pub(super) fn alone(other: &mut Command) -> &mut Command {
    other.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).env_remove("LARP_LOG_FILE").creation_flags(CREATE_NO_WINDOW | IDLE_PRIORITY_CLASS)
}

/// The file, open for nobody else until it is dropped.
fn held(file: &Path) -> Option<File> {
    OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(file).ok()
}

/// Has the process that works behind the last game stop, if there is one, and waits for it.
pub(super) fn stop_later(folder: &Path) {
    let (lock, stop) = (folder.join(LOCK), folder.join(STOP));
    if !lock.exists() || held(&lock).is_some() {
        return;
    }
    println!("native         pipelines are being made in the background: that stops now");
    if std::fs::write(&stop, b"").is_err() {
        return;
    }
    let began = Instant::now();
    while held(&lock).is_none() && began.elapsed() < PATIENCE + Duration::from_secs(5) {
        std::thread::sleep(LOOK);
    }
    let _ = std::fs::remove_file(&stop);
}

// ---- What the two processes tell each other ----------------------------------------------------------------------------------------------

/// How far it is: how many pipelines were looked at, how many are missing and made, the same two by what they cost,
/// and the compute-first work/count (`early`, `first`) — matching `native/crates/rinphetamin-pc/src/render/prepare.rs`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Far {
    looked: u32,
    missing: u32,
    made: u32,
    work: u32,
    done: u32,
    early: u32,
    first: u32,
}

impl Far {
    /// It has looked, and all it found missing is done.
    fn all_made(self) -> bool {
        self.looked > 0 && self.made == self.missing
    }
}

/// The page as `native/`'s `render/prepare.rs` has it: both MUST share the exact same layout.
#[repr(C)]
struct Sheet {
    far: [AtomicU32; 7],
    stop: AtomicU32,
    whole: AtomicU32,
    /// The names of the driver's files, which the game's program asks for itself.
    len: AtomicU32,
    text: [AtomicU8; 16 << 10],
}

const _: () = assert!(std::mem::offset_of!(Sheet, far) == 0);
const _: () = assert!(std::mem::offset_of!(Sheet, stop) == 28);
const _: () = assert!(std::mem::offset_of!(Sheet, whole) == 32);
const _: () = assert!(std::mem::offset_of!(Sheet, len) == 36);
const _: () = assert!(std::mem::offset_of!(Sheet, text) == 40);

/// Where the program looks for the page's handle and that of the process that started it.
const SHARED: &str = "TEQUILA_SHARED";

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: ours, once.
        unsafe { CloseHandle(self.0) };
    }
}

struct Shared {
    memory: Handle,
    at: *const Sheet,
}

impl Shared {
    fn new() -> Result<Shared> {
        let inherited = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: std::ptr::null_mut(), bInheritHandle: 1 };
        // SAFETY: a plain creation: memory without a file or a name, all noughts.
        let memory = unsafe { CreateFileMappingW(INVALID_HANDLE_VALUE, &inherited, PAGE_READWRITE, 0, size_of::<Sheet>() as u32, std::ptr::null()) };
        if memory.is_null() {
            return Err(std::io::Error::last_os_error()).context("memory for two processes");
        }
        let memory = Handle(memory);
        // SAFETY: a view of all of it.
        let at = unsafe { MapViewOfFile(memory.0, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, size_of::<Sheet>()) }.Value;
        if at.is_null() {
            return Err(std::io::Error::last_os_error()).context("memory for two processes");
        }
        Ok(Shared { memory, at: at.cast() })
    }

    fn sheet(&self) -> &Sheet {
        // SAFETY: a view as large as a sheet, there as long as this; it is all atomics, for which any bytes will do.
        unsafe { &*self.at }
    }

    fn far(&self) -> Far {
        let [looked, missing, made, work, done, early, first] = std::array::from_fn(|i| self.sheet().far[i].load(Ordering::Acquire));
        Far { looked, missing, made, work, done, early, first }
    }

    fn names(&self) -> Vec<String> {
        let sheet = self.sheet();
        let len = (sheet.len.load(Ordering::Acquire) as usize).min(sheet.text.len());
        let bytes: Vec<u8> = sheet.text[..len].iter().map(|b| b.load(Ordering::Relaxed)).collect();
        String::from_utf8_lossy(&bytes).lines().map(str::to_owned).collect()
    }
}

/// Strictly matches NVIDIA's per-program `.nvph` DXCache files (`driver.rs::of_program`), never touching `D3DSCache`.
fn nvidia_nvph(name: &str) -> Option<&str> {
    let hex = name.strip_prefix(r"NVIDIA\DXCache\")?.strip_suffix(".nvph")?;
    ((1..=16).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(name)
}

/// Removes temporary NVIDIA `.nvph` DXCache files written during full offline pipeline compilation
/// so the first gameplay launch does not stall ~2 s / waste ~3.6 GB RAM re-reading them.
fn forget_driver_cache(names: &[String]) -> u64 {
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return 0 };
    forget_driver_cache_in(&local, names)
}

fn forget_driver_cache_in(local: &Path, names: &[String]) -> u64 {
    let paths: std::collections::BTreeSet<PathBuf> = names.iter().filter_map(|n| nvidia_nvph(n)).map(|n| local.join(n)).collect();
    let mut freed = 0;
    for path in paths {
        let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
        if std::fs::remove_file(&path).is_ok() {
            freed += bytes;
        }
    }
    freed
}

impl Drop for Shared {
    fn drop(&mut self) {
        // SAFETY: the view made in `new`, once.
        unsafe { UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.at.cast_mut().cast() }) };
    }
}

/// Runs the process that compiles to its end. `look` hears what is new and says whether to go on (it is asked again and again). Whether nothing is missing then.
fn with_sheet(mut other: Command, look: &dyn Fn(Far) -> bool) -> Result<bool> {
    let shared = Shared::new()?;
    // SAFETY: a handle of this process that says no more than whether it still runs; one started from here on can have it.
    let own = Handle(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 1, std::process::id()) });
    if own.0.is_null() {
        return Err(std::io::Error::last_os_error()).context("a handle of this process");
    }
    other.env(SHARED, format!("{},{}", shared.memory.0 as usize, own.0 as usize));
    let mut other = other.spawn().context("starting the program that makes the pipelines")?;
    let (mut last, mut heard, mut stopped, mut hung) = (None, Instant::now(), None::<Instant>, false);
    let ended = loop {
        if let Some(ended) = other.try_wait()? {
            break ended;
        }
        let far = shared.far();
        if last != Some(far) {
            (last, heard) = (Some(far), Instant::now());
        }
        if !look(far) && stopped.is_none() {
            shared.sheet().stop.store(1, Ordering::Release);
            stopped = Some(Instant::now());
        }
        hung |= far.missing == 0 && heard.elapsed() > SILENT;
        if hung || stopped.is_some_and(|since| since.elapsed() > PATIENCE) {
            let _ = other.kill();
        }
        std::thread::sleep(LOOK);
    };
    look(shared.far());
    let names = shared.names();
    let freed = forget_driver_cache(&names);
    if freed > 0 {
        println!("native         removed {} MiB of temporary NVIDIA driver cache (.nvph)", freed >> 20);
    }
    if hung {
        bail!("nothing was heard of the program that makes the pipelines for {} s", SILENT.as_secs());
    }
    if !ended.success() && stopped.is_none() {
        bail!("the program that makes the pipelines ended with {ended}");
    }
    Ok(shared.sheet().whole.load(Ordering::Acquire) != 0)
}

#[cfg(test)]
mod tests {
    use super::super::tests::Scratch;
    use super::*;
    use std::cell::RefCell;

    fn job(at: &Path) -> Job {
        Job { program: at.join("native/tequila.exe"), threads: 9, log: None, card: "card one".into(), cache: at.join("cache") }
    }

    #[test]
    fn a_job_comes_through_the_command_line() {
        for log in [None, Some(PathBuf::from("C:/logs/a b.log"))] {
            let job = Job { log, ..job(Path::new("C:/games")) };
            let given: Vec<_> = job.command("native-later").unwrap().get_args().skip(1).map(PathBuf::from).collect();
            assert_eq!(Job::read(&given).unwrap(), job);
        }
        assert!(Job::read(&[]).is_err());
    }

    #[test]
    fn done_is_for_this_card_and_these_files_and_an_empty_cache_is_not() {
        let at = Scratch::new("done");
        let (job, folder) = (job(&at.0), at.0.join("native"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(at.0.join("cache/pipelines/pc")).unwrap();
        assert!(!job.has_list());
        std::fs::write(at.0.join("cache").join(LISTS[0]), b"VICPSOS1").unwrap();
        assert!(!job.has_list());
        std::fs::write(at.0.join("cache").join(LISTS[0]), b"VICPSOS1 and more").unwrap();
        assert!(job.has_list());
        std::fs::write(folder.join(DONE), format!("{} 17", name("card one", &folder))).unwrap();
        assert!(!job.is_done());
        std::fs::write(at.0.join("cache/pipelines/pc/pipelines.list"), b"x").unwrap();
        assert!(job.is_done());
        // A session that met a few more changes nothing; the first one, which met them all, does.
        std::fs::write(at.0.join("cache").join(LISTS[0]), vec![0; 100 << 10]).unwrap();
        assert!(job.is_done());
        std::fs::write(at.0.join("cache").join(LISTS[0]), vec![0; 1 << 20]).unwrap();
        assert!(!job.is_done());
        std::fs::write(at.0.join("cache").join(LISTS[0]), b"VICPSOS1 and more").unwrap();
        assert!(!Job { card: "card two".into(), ..job }.is_done());
        let before = name("card", &folder);
        assert_eq!(before, name("card", &folder));
        assert_ne!(before, name("card, driver 2", &folder));
        std::fs::write(folder.join("render.pack"), b"x").unwrap();
        assert_ne!(before, name("card", &folder));
    }

    /// The other process of the test below: this test program once more, which does what the game's does with the page.
    #[test]
    fn stands_in_for_the_program_that_compiles() {
        let Ok(how) = std::env::var("TEQUILA_TEST_COMPILES") else { return };
        let handle = std::env::var(SHARED).unwrap().split_once(',').unwrap().0.parse::<usize>().unwrap();
        // SAFETY: the handle this process inherited, and a view of all of it.
        let sheet = unsafe { &*MapViewOfFile(handle as HANDLE, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, size_of::<Sheet>()).Value.cast::<Sheet>() };
        for made in 0..=4 {
            [100, 4, made, 40, made * 10, 20, 4u32.saturating_sub(made)].iter().zip(&sheet.far).for_each(|(n, to)| to.store(*n, Ordering::Release));
            std::thread::sleep(Duration::from_millis(500));
            if sheet.stop.load(Ordering::Acquire) != 0 {
                return;
            }
        }
        assert_ne!(how, "fails");
        sheet.whole.store(1, Ordering::Release);
    }

    #[test]
    fn driver_cache_cleanup_removes_only_nvidia_nvph() {
        let at = Scratch::new("nvph");
        let keep_d3d = at.0.join(r"D3DSCache\deadbeef\shader.dxcache");
        let rm_nv = at.0.join(r"NVIDIA\DXCache\0002a91ab3aa6b95.nvph");
        let keep_txt = at.0.join(r"NVIDIA\DXCache\settings.txt");
        for p in [&keep_d3d, &rm_nv, &keep_txt] {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, [1u8; 64]).unwrap();
        }
        let names = [
            r"D3DSCache\deadbeef\shader.dxcache",
            r"NVIDIA\DXCache\0002a91ab3aa6b95.nvph",
            r"NVIDIA\DXCache\settings.txt",
            r"NVIDIA\DXCache\..\bad.nvph",
        ]
        .map(str::to_owned);
        assert_eq!(forget_driver_cache_in(&at.0, &names), 64);
        assert!(!rm_nv.exists() && keep_d3d.exists() && keep_txt.exists());
    }

    #[test]
    fn effective_threads_caps_auto_and_steps_down_on_retry() {
        assert!(effective_threads(1, 0) <= 16);
        assert!(effective_threads(1, 0) >= 2);
        assert_eq!(effective_threads(24, 0), 24);
        assert_eq!(effective_threads(24, 1), 10);
        assert_eq!(effective_threads(24, 2), 4);
        assert_eq!(effective_threads(2, 2), 2);
    }

    #[test]
    fn a_start_without_a_list_is_through_when_all_it_found_is_made() {
        let far = |looked, missing, made| Far { looked, missing, made, ..Far::default() };
        assert!(far(9, 9, 9).all_made() && far(9, 0, 0).all_made());
        // Broken off, or ended before it had looked.
        assert!(!far(9, 9, 8).all_made() && !far(0, 0, 0).all_made());
    }

    #[test]
    fn the_other_process_says_how_far_it_is_and_stops_when_asked() {
        let other = |how: &str| {
            let mut other = Command::new(std::env::current_exe().unwrap());
            other.args(["--exact", "native::prepare::tests::stands_in_for_the_program_that_compiles"]).env("TEQUILA_TEST_COMPILES", how);
            other.stdout(Stdio::null()).stderr(Stdio::null());
            other
        };
        let heard = RefCell::new(Vec::new());
        assert!(with_sheet(other("all"), &|far| (heard.borrow_mut().push(far), true).1).unwrap());
        assert_eq!(heard.borrow().last(), Some(&Far { looked: 100, missing: 4, made: 4, work: 40, done: 40, early: 20, first: 0 }));
        assert!(heard.borrow().iter().any(|far| far.made == 2));
        assert!(!with_sheet(other("all"), &|far| far.made < 1).unwrap());
        assert!(with_sheet(other("fails"), &|_| true).is_err());
    }

    #[test]
    fn the_next_start_has_the_one_in_the_background_stop() {
        let at = Scratch::new("later");
        let folder = at.0.clone();
        stop_later(&folder);
        let lock = held(&folder.join(LOCK)).unwrap();
        assert!(held(&folder.join(LOCK)).is_none());
        let stop = folder.join(STOP);
        let other = std::thread::spawn(move || {
            while !stop.exists() {
                std::thread::sleep(Duration::from_millis(20));
            }
            drop(lock);
        });
        stop_later(&folder);
        other.join().unwrap();
        assert!(held(&folder.join(LOCK)).is_some() && !folder.join(STOP).exists());
    }
}
