//! Universal GTA VI Vietnamese localization (`NerverDieTeamViethoa`: `.dtx` + `.gfx`) loader DLL
//! for R&S Studio v0.7.1+ (both Native PC Renderer `native\rinphetamin.exe` and Classic `rinphetamin.exe`).
//!
//! Architecture & Ground Truth (verified on Xbox Series 1.0.2.1, PE TimeDateStamp `0x6AF783D4`):
//! 1. `mods::load_mods()` in R&S Studio Native (`start.rs:200`) loads `mods\*.dll` BEFORE
//!    `rinphetamin_input::install` (`start.rs:254`), where `larp_game::prompts::hook::install` checks
//!    that `[base + 0x062F3388]` still points inside the title image (`Refused::NotATitlePointer`).
//! 2. In R&S Studio Classic (`run.rs:527`), `deferred_mods.load()` loads `mods\*.dll` right before
//!    `spawn_main` enters `base + 0x056A1EC8`.
//! 3. Therefore, on `DLL_PROCESS_ATTACH` we perform zero heap/file work and arm a 1-shot gate on
//!    the title's `mainCRTStartup` (`RVA 0x056A1EC8`, exact 14-byte prologue verified).
//! 4. When R&S Studio jumps to `base + 0x056A1EC8` (after all R&S Studio hooks are in place and before
//!    any title instruction runs), `title_entry_gate` restores `0x056A1EC8`, loads `.dtx` + `.gfx`,
//!    installs the 14-byte trampoline detour on `LookupInTable` (`RVA 0x004FFE10`), chains
//!    `movie_address_hook` onto `MOVIE_ADDRESS_BUILDER` (`RVA 0x062F3388`), logs status to
//!    `rinphetamin-VietHoa.log`, and enters the restored `mainCRTStartup`.

use std::cell::UnsafeCell;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::mem::offset_of;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// Build-specific constants verified against `game_scarlett_master.exe` / `native\rinphetamin.exe`
/// (Xbox Series 1.0.2.1, PE `TimeDateStamp == 0x6AF783D4`, `SizeOfImage >= 0x0B06D000`).
mod build_1_0_2_1 {
    pub(super) const PE_TIMESTAMP: u32 = 0x6AF7_83D4;
    pub(super) const MIN_SIZE_OF_IMAGE: u32 = 0x0B06_D000;

    /// Title `AddressOfEntryPoint` (`mainCRTStartup`), runtime RVA.
    pub(super) const TITLE_ENTRY_RVA: usize = 0x056A_1EC8;
    /// Exact first 14 bytes at `0x056A1EC8`:
    /// `48 83 EC 28` (`sub rsp, 0x28`), `E8 0B 00 00 00` (`call __security_init_cookie`),
    /// `48 83 C4 28` (`add rsp, 0x28`), `E9 ...` (`jmp __scrt_common_main_seh`).
    pub(super) const TITLE_ENTRY_PROLOGUE: [u8; 14] = [
        0x48, 0x83, 0xEC, 0x28, 0xE8, 0x0B, 0x00, 0x00, 0x00, 0x48, 0x83, 0xC4, 0x28, 0xE9,
    ];

    /// `CTextFile::LookupInTable`, runtime RVA.
    pub(super) const LOOKUP_IN_TABLE_RVA: usize = 0x004F_FE10;
    /// Exact 14-byte zero-RIP-relative prologue at `0x004FFE10`:
    /// `56` (`push rsi`), `48 83 EC 20` (`sub rsp, 0x20`), `89 C8` (`mov eax, ecx`),
    /// `F7 D0` (`not eax`), `A9 FF FF 3F 00` (`test eax, 0x3fffff`).
    pub(super) const LOOKUP_PROLOGUE: [u8; 14] = [
        0x56, 0x48, 0x83, 0xEC, 0x20, 0x89, 0xC8, 0xF7, 0xD0, 0xA9, 0xFF, 0xFF, 0x3F, 0x00,
    ];

    /// `CSimpleTextEntry` vtable base & relocated slot[1] target, runtime RVAs.
    pub(super) const TEXT_VTABLE_BASE_RVA: usize = 0x0650_1A20;
    pub(super) const TEXT_VTABLE_SLOT_RVA: usize = 0x0650_1A28;
    pub(super) const TEXT_VTABLE_TARGET_RVA: usize = 0x0375_6770;

    /// Scaleform movie address builder function pointer slot & `UiString::assign`, runtime RVAs.
    pub(super) const MOVIE_ADDRESS_BUILDER_RVA: usize = 0x062F_3388;
    pub(super) const STRING_ASSIGN_RVA: usize = 0x00EB_BA60;
}

// ---------------------------------------------------------------------------
// Minimal Win32 FFI (zero external crate dependencies)
// ---------------------------------------------------------------------------

const DLL_PROCESS_ATTACH: u32 = 1;
const MEM_COMMIT: u32 = 0x1000;
const MEM_RESERVE: u32 = 0x2000;
const PAGE_NOACCESS: u32 = 0x01;
const PAGE_READONLY: u32 = 0x02;
const PAGE_READWRITE: u32 = 0x04;
const PAGE_WRITECOPY: u32 = 0x08;
const PAGE_EXECUTE_READ: u32 = 0x20;
const PAGE_EXECUTE_READWRITE: u32 = 0x40;
const PAGE_EXECUTE_WRITECOPY: u32 = 0x80;
const PAGE_GUARD: u32 = 0x100;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct MemoryBasicInformation {
    base_address: usize,
    allocation_base: usize,
    allocation_protect: u32,
    partition_id: u16,
    _pad0: u16,
    region_size: usize,
    state: u32,
    protect: u32,
    mem_type: u32,
    _pad1: u32,
}

const _: () = assert!(std::mem::size_of::<MemoryBasicInformation>() == 48);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn DisableThreadLibraryCalls(hlibmodule: *mut c_void) -> i32;
    fn GetModuleHandleW(lpmodulename: *const u16) -> *mut c_void;
    fn GetModuleFileNameW(hmodule: *mut c_void, lpfilename: *mut u16, nsize: u32) -> u32;
    fn GetCurrentProcess() -> *mut c_void;
    fn VirtualAlloc(
        lpaddress: *const c_void,
        dwsize: usize,
        flallocationtype: u32,
        flprotect: u32,
    ) -> *mut c_void;
    fn VirtualProtect(
        lpaddress: *const c_void,
        dwsize: usize,
        flnewprotect: u32,
        lpfloldprotect: *mut u32,
    ) -> i32;
    fn VirtualQuery(
        lpaddress: *const c_void,
        lpbuffer: *mut MemoryBasicInformation,
        dwlength: usize,
    ) -> usize;
    fn FlushInstructionCache(
        hprocess: *mut c_void,
        lpbaseaddress: *const c_void,
        dwsize: usize,
    ) -> i32;
    fn CreateThread(
        lpthreadattributes: *const c_void,
        dwstacksize: usize,
        lpstartaddress: unsafe extern "system" fn(*mut c_void) -> u32,
        lpparameter: *mut c_void,
        dwcreationflags: u32,
        lpthreadid: *mut u32,
    ) -> *mut c_void;
    fn CloseHandle(hobject: *mut c_void) -> i32;
    fn Sleep(dwmilliseconds: u32);
}

// ---------------------------------------------------------------------------
// Thread-safe file logger (`<mods_dir>\rinphetamin-VietHoa.log`)
// ---------------------------------------------------------------------------

struct Logger {
    start: Instant,
    file: Mutex<Option<File>>,
}

static LOGGER: OnceLock<Logger> = OnceLock::new();

fn init_logger(dll_dir: Option<&Path>) {
    let _ = LOGGER.get_or_init(|| {
        let file = dll_dir.and_then(|dir| {
            OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(dir.join("rinphetamin-VietHoa.log"))
                .ok()
        });
        Logger {
            start: Instant::now(),
            file: Mutex::new(file),
        }
    });
}

fn log_line(msg: &str) {
    let Some(logger) = LOGGER.get() else {
        return;
    };
    let ms = logger.start.elapsed().as_millis();
    if let Ok(mut guard) = logger.file.lock()
        && let Some(file) = guard.as_mut()
    {
        let _ = writeln!(file, "[+{ms:>6} ms] {msg}");
        let _ = file.flush();
    }
}

// ---------------------------------------------------------------------------
// Scaleform GFX header check (`GFX` + version + u32 LE uncompressed length)
// ---------------------------------------------------------------------------

const GFX_HEADER_BYTES: usize = 8;

#[must_use]
fn gfx_names_movie(header: &[u8; GFX_HEADER_BYTES], len: usize) -> bool {
    let [b'G', b'F', b'X', _, length @ ..] = *header else {
        return false;
    };
    usize::try_from(u32::from_le_bytes(length)).is_ok_and(|length| length == len)
}

// ---------------------------------------------------------------------------
// DTXT0001 / DTXT0002 parser & collision-guarded TextPack
// ---------------------------------------------------------------------------

const MAGIC_V1: &[u8; 8] = b"DTXT0001";
const MAGIC_V2: &[u8; 8] = b"DTXT0002";
const UNGUARDED: u32 = u32::MAX;

/// Exact 16-byte layout of RAGE 9's `CSimpleTextEntry` (`sizeof == 0x10`).
#[repr(C)]
struct SimpleTextEntry {
    vtable: usize,
    text: *const c_char,
}

const _: () = assert!(std::mem::size_of::<SimpleTextEntry>() == 0x10);

// SAFETY: `SimpleTextEntry` instances and `_trans_arena` are boxed and immutable for process lifetime.
unsafe impl Send for SimpleTextEntry {}
unsafe impl Sync for SimpleTextEntry {}

#[derive(Clone, Copy)]
struct Entry {
    orig_off: u32,
    orig_len: u32,
    trans_off: u32,
}

#[derive(Clone, Copy)]
enum Slot {
    One(u32),
    Many { start: u32, len: u16 },
}

struct TextPack {
    vtable_addr: usize,
    orig_arena: Box<[u8]>,
    _trans_arena: Box<[u8]>,
    entries: Box<[Entry]>,
    simple_entries: Box<[SimpleTextEntry]>,
    overflow: Box<[u32]>,
    by_key: HashMap<u32, Slot>,
    tables: usize,
    strings: usize,
    guarded: usize,
    collisions: usize,
}

impl TextPack {
    fn from_files(paths: &[PathBuf], vtable_addr: usize) -> Result<Self, String> {
        let mut orig_arena = Vec::new();
        let mut trans_arena = Vec::new();
        let mut entries = Vec::new();
        let mut grouped: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut tables = 0usize;
        let mut guarded = 0usize;

        for path in paths {
            let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let (file_tables, file_guarded) = parse_dtx(
                &bytes,
                &mut orig_arena,
                &mut trans_arena,
                &mut entries,
                &mut grouped,
            )
            .map_err(|why| format!("{}: {why}", path.display()))?;
            tables += file_tables;
            guarded += file_guarded;
        }

        let strings = entries.len();
        let unique_keys = grouped.len();
        let collisions = strings.saturating_sub(unique_keys);

        let mut overflow = Vec::new();
        let mut by_key = HashMap::with_capacity(unique_keys);
        for (key, ids) in grouped {
            if ids.len() == 1 {
                by_key.insert(key, Slot::One(ids[0]));
            } else {
                let start = u32::try_from(overflow.len())
                    .map_err(|_| "overflow index exceeded u32")?;
                let len = u16::try_from(ids.len())
                    .map_err(|_| "collision bucket exceeded u16")?;
                overflow.extend(ids);
                by_key.insert(key, Slot::Many { start, len });
            }
        }

        // Box `trans_arena` before taking interior pointers so moving `TextPack` never relocates strings.
        let trans_box = trans_arena.into_boxed_slice();
        let trans_base = trans_box.as_ptr();
        let simple_entries: Box<[SimpleTextEntry]> = entries
            .iter()
            .map(|e| SimpleTextEntry {
                vtable: vtable_addr,
                // SAFETY: `e.trans_off` lies inside `trans_box` and is NUL-terminated.
                text: unsafe { trans_base.add(e.trans_off as usize).cast::<c_char>() },
            })
            .collect::<Vec<_>>()
            .into_boxed_slice();

        Ok(Self {
            vtable_addr,
            orig_arena: orig_arena.into_boxed_slice(),
            _trans_arena: trans_box,
            entries: entries.into_boxed_slice(),
            simple_entries,
            overflow: overflow.into_boxed_slice(),
            by_key,
            tables,
            strings,
            guarded,
            collisions,
        })
    }

    fn lookup_entry(&self, key: u32, original: &[u8]) -> Option<&SimpleTextEntry> {
        let slot = *self.by_key.get(&key)?;
        match slot {
            Slot::One(id) => self.match_entry(id, original),
            Slot::Many { start, len } => {
                let slice = &self.overflow[start as usize..start as usize + len as usize];
                for &id in slice {
                    if let Some(entry) = self.match_entry(id, original) {
                        return Some(entry);
                    }
                }
                None
            }
        }
    }

    fn match_entry(&self, id: u32, original: &[u8]) -> Option<&SimpleTextEntry> {
        let e = self.entries[id as usize];
        if e.orig_len != UNGUARDED {
            let start = e.orig_off as usize;
            let end = start + e.orig_len as usize;
            if &self.orig_arena[start..end] != original {
                return None;
            }
        }
        Some(&self.simple_entries[id as usize])
    }
}

fn read_u32(bytes: &[u8], pos: &mut usize) -> Result<u32, String> {
    let end = pos.checked_add(4).ok_or("offset overflow")?;
    let chunk: [u8; 4] = bytes
        .get(*pos..end)
        .ok_or("unexpected EOF reading u32")?
        .try_into()
        .unwrap();
    *pos = end;
    Ok(u32::from_le_bytes(chunk))
}

fn read_u64(bytes: &[u8], pos: &mut usize) -> Result<u64, String> {
    let end = pos.checked_add(8).ok_or("offset overflow")?;
    let chunk: [u8; 8] = bytes
        .get(*pos..end)
        .ok_or("unexpected EOF reading u64")?
        .try_into()
        .unwrap();
    *pos = end;
    Ok(u64::from_le_bytes(chunk))
}

fn parse_dtx(
    bytes: &[u8],
    orig_arena: &mut Vec<u8>,
    trans_arena: &mut Vec<u8>,
    entries: &mut Vec<Entry>,
    grouped: &mut HashMap<u32, Vec<u32>>,
) -> Result<(usize, usize), String> {
    let magic = bytes.get(..8).ok_or("file shorter than 8-byte header")?;
    let is_v2 = if magic == MAGIC_V2 {
        true
    } else if magic == MAGIC_V1 {
        false
    } else {
        return Err("unsupported .dtx magic (expected DTXT0001 or DTXT0002)".into());
    };

    let mut pos = 8usize;
    let mut tables = 0usize;
    let mut guarded = 0usize;

    while pos < bytes.len() {
        let _table_id = read_u64(bytes, &mut pos)?;
        let count = read_u32(bytes, &mut pos)? as usize;
        let payload_bytes = read_u32(bytes, &mut pos)? as usize;
        let table_end = pos
            .checked_add(payload_bytes)
            .ok_or("table payload overflow")?;
        if table_end > bytes.len() {
            return Err(format!(
                "table {tables} payload runs past EOF ({table_end} > {})",
                bytes.len()
            ));
        }

        let mut cur = pos;
        for _ in 0..count {
            let key = read_u32(bytes, &mut cur)?;
            let (orig_off, orig_len, trans_slice) = if is_v2 {
                let olen = read_u32(bytes, &mut cur)? as usize;
                let tlen = read_u32(bytes, &mut cur)? as usize;
                let oend = cur.checked_add(olen).ok_or("orig length overflow")?;
                let tend = oend.checked_add(tlen).ok_or("trans length overflow")?;
                if tend > table_end {
                    return Err(format!("entry in table {tables} runs past table end"));
                }
                let orig = &bytes[cur..oend];
                let trans = &bytes[oend..tend];
                cur = tend;

                let off = u32::try_from(orig_arena.len())
                    .map_err(|_| "orig_arena exceeded 4 GiB")?;
                orig_arena.extend_from_slice(orig);
                guarded += 1;
                (
                    off,
                    u32::try_from(olen).map_err(|_| "orig_len exceeded u32")?,
                    trans,
                )
            } else {
                let tlen = read_u32(bytes, &mut cur)? as usize;
                let tend = cur.checked_add(tlen).ok_or("trans length overflow")?;
                if tend > table_end {
                    return Err(format!("entry in table {tables} runs past table end"));
                }
                let trans = &bytes[cur..tend];
                cur = tend;
                (0, UNGUARDED, trans)
            };

            let trans_clean = trans_slice.split(|&b| b == 0).next().unwrap_or(&[]);
            let trans_off = u32::try_from(trans_arena.len())
                .map_err(|_| "trans_arena exceeded 4 GiB")?;
            trans_arena.extend_from_slice(trans_clean);
            trans_arena.push(0);

            let id = u32::try_from(entries.len()).map_err(|_| "entry count exceeded u32")?;
            entries.push(Entry {
                orig_off,
                orig_len,
                trans_off,
            });
            grouped.entry(key).or_default().push(id);
        }

        if cur != table_end {
            return Err(format!(
                "table {tables} ended at {cur}, expected {table_end}"
            ));
        }
        pos = table_end;
        tables += 1;
    }

    Ok((tables, guarded))
}

// ---------------------------------------------------------------------------
// LookupInTable detour (`RVA 0x004FFE10`)
// ---------------------------------------------------------------------------

type LookupFn = unsafe extern "system" fn(u32, u32) -> *const c_void;

static ORIG_LOOKUP: AtomicUsize = AtomicUsize::new(0);
static TEXT_PACK: OnceLock<TextPack> = OnceLock::new();
static TEXT_HITS: AtomicU64 = AtomicU64::new(0);

extern "system" fn lookup_hook(str_index: u32, key: u32) -> *const c_void {
    let orig_addr = ORIG_LOOKUP.load(Acquire);
    if orig_addr == 0 {
        return std::ptr::null();
    }
    // SAFETY: executable trampoline built from `LookupInTable`'s verified 14-byte prologue.
    let orig_fn: LookupFn = unsafe { std::mem::transmute(orig_addr) };
    let orig_entry = unsafe { orig_fn(str_index, key) };
    if orig_entry.is_null() {
        return orig_entry;
    }
    let Some(pack) = TEXT_PACK.get() else {
        return orig_entry;
    };
    // SAFETY: `LookupInTable` returns a live `CTextEntry*`; its first qword is its vtable pointer.
    let vtable = unsafe { *(orig_entry as *const usize) };
    if vtable != pack.vtable_addr {
        return orig_entry;
    }
    // SAFETY: verified `CSimpleTextEntry` (`{ vtable: usize, text: *const c_char }`).
    let orig_text = unsafe { *(orig_entry.cast::<u8>().add(8).cast::<*const c_char>()) };
    if orig_text.is_null() {
        return orig_entry;
    }
    // SAFETY: non-null NUL-terminated string inside the title's `CSimpleTextEntry`.
    let orig_bytes = unsafe { CStr::from_ptr(orig_text).to_bytes() };
    if let Some(vi_entry) = pack.lookup_entry(key, orig_bytes) {
        let hits = TEXT_HITS.fetch_add(1, Relaxed) + 1;
        if hits == 1 || hits == 16 || hits == 256 {
            let sample = unsafe { CStr::from_ptr(vi_entry.text).to_string_lossy() };
            log_line(&format!(
                "text hit #{hits}: str_index={str_index}, key={key:#010x}, sample=\"{sample}\""
            ));
        }
        return (vi_entry as *const SimpleTextEntry).cast::<c_void>();
    }
    orig_entry
}

// ---------------------------------------------------------------------------
// Scaleform GFX font replacement (chained after `larp_game::prompts::hook`)
// ---------------------------------------------------------------------------

const TEXT_BUFFER_BYTES: usize = 512;
const STRING_FLAG_MASK: usize = 3;
const STRING_TEXT_OFFSET_BYTES: usize = 12;

#[repr(transparent)]
#[derive(Clone, Copy)]
struct UiString(usize);

#[repr(C)]
struct Location {
    kind: u32,
    name: UiString,
}

const _: () = assert!(offset_of!(Location, kind) == 0 && offset_of!(Location, name) == 8);

type BuildAddress = unsafe extern "system" fn(*mut c_void, *mut UiString, *const Location);
type AssignString = unsafe extern "system" fn(*mut UiString, *const c_char);

struct GfxReplacement {
    file_name: String,
    orig_len: usize,
    orig_hash: u64,
    bytes: &'static [u8],
}

struct GfxHookState {
    prev_builder: BuildAddress,
    assign_string: AssignString,
    fonts: Vec<GfxReplacement>,
    remembered: Mutex<Vec<(String, usize)>>,
}

static GFX_STATE: OnceLock<GfxHookState> = OnceLock::new();

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn parse_gfx_spec(file_name: &str) -> Option<(usize, u64)> {
    let stem = file_name
        .strip_suffix(".gfx")
        .or_else(|| file_name.strip_suffix(".GFX"))?;
    let (len_str, hash_str) = stem.split_once('-')?;
    if hash_str.len() != 16 {
        return None;
    }
    let orig_len = len_str.parse::<usize>().ok()?;
    let orig_hash = u64::from_str_radix(hash_str, 16).ok()?;
    (orig_len >= GFX_HEADER_BYTES).then_some((orig_len, orig_hash))
}

fn load_gfx_fonts(paths: &[PathBuf]) -> Vec<GfxReplacement> {
    let mut out = Vec::new();
    for path in paths {
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some((orig_len, orig_hash)) = parse_gfx_spec(file_name) else {
            log_line(&format!(
                "gfx warn: skipping {} (expected <size>-<fnv1a64>.gfx)",
                path.display()
            ));
            continue;
        };
        let Ok(raw) = std::fs::read(path) else {
            log_line(&format!("gfx warn: could not read {}", path.display()));
            continue;
        };
        let valid = raw
            .first_chunk::<GFX_HEADER_BYTES>()
            .is_some_and(|hdr| gfx_names_movie(hdr, raw.len()));
        if !valid {
            log_line(&format!(
                "gfx warn: {} is not a valid uncompressed GFX movie; skipped",
                path.display()
            ));
            continue;
        }
        let leaked: &'static [u8] = Box::leak(raw.into_boxed_slice());
        out.push(GfxReplacement {
            file_name: file_name.to_owned(),
            orig_len,
            orig_hash,
            bytes: leaked,
        });
    }
    out
}

unsafe fn read_ui_text(string: UiString) -> Option<String> {
    let block = string.0 & !STRING_FLAG_MASK;
    if block == 0 {
        return None;
    }
    let from = block.checked_add(STRING_TEXT_OFFSET_BYTES)? as *const u8;
    let mut buf = [0u8; TEXT_BUFFER_BYTES];
    for (i, slot) in buf.iter_mut().enumerate() {
        // SAFETY: live Scaleform string block owned by the caller for the duration of this call.
        let byte = unsafe { from.add(i).read() };
        if byte == 0 {
            return (i > 0)
                .then(|| std::str::from_utf8(&buf[..i]).ok().map(str::to_owned))
                .flatten();
        }
        *slot = byte;
    }
    None
}

fn parse_in_memory(text: &str) -> Option<(usize, usize, &str)> {
    let (fields, tag) = text.strip_prefix("memory:$")?.split_once(':')?;
    let mut parts = fields.split(',');
    let addr = usize::from_str_radix(parts.next()?, 16).ok()?;
    let len = parts.next()?.parse::<usize>().ok()?;
    (addr != 0 && len >= GFX_HEADER_BYTES).then_some((addr, len, tag))
}

fn build_viethoa_address(movie: &[u8], tag_name: &str) -> Option<CString> {
    CString::new(format!(
        "memory:${:016X},{},0:viethoa:{tag_name}",
        movie.as_ptr().addr(),
        movie.len()
    ))
    .ok()
}

extern "system" fn movie_address_hook(
    this: *mut c_void,
    out: *mut UiString,
    location: *const Location,
) {
    let Some(state) = GFX_STATE.get() else {
        return;
    };
    // Chain previous builder first (`larp_game::prompts::hook` -> title's original builder).
    unsafe { (state.prev_builder)(this, out, location) };
    if out.is_null() || location.is_null() {
        return;
    }
    let (Location { kind, name }, answer) =
        unsafe { (location.read_unaligned(), out.read_unaligned()) };
    if kind != 0 && kind != 3 {
        return;
    }
    let Some(answer_text) = (unsafe { read_ui_text(answer) }) else {
        return;
    };
    let Some((addr, len, tag)) = parse_in_memory(&answer_text) else {
        return;
    };

    let matched_idx = if let Some(idx) = state.fonts.iter().position(|f| f.orig_len == len) {
        // SAFETY: title holds movie memory readable during this callback.
        let slice = unsafe { std::slice::from_raw_parts(addr as *const u8, len) };
        let valid = slice
            .first_chunk::<GFX_HEADER_BYTES>()
            .is_some_and(|hdr| gfx_names_movie(hdr, len));
        if valid {
            let hash = fnv1a_64(slice);
            state.fonts[idx..]
                .iter()
                .position(|f| f.orig_len == len && f.orig_hash == hash)
                .map(|off| idx + off)
        } else {
            None
        }
    } else {
        None
    };

    let repl_idx = if let Some(idx) = matched_idx {
        if kind == 0 {
            let mut rem = state.remembered.lock().unwrap_or_else(|e| e.into_inner());
            rem.retain(|(t, _)| t != tag);
            rem.push((tag.to_owned(), idx));
        }
        Some(idx)
    } else if kind == 3 {
        let rem = state.remembered.lock().unwrap_or_else(|e| e.into_inner());
        rem.iter().find(|(t, _)| t == tag).map(|(_, idx)| *idx)
    } else {
        None
    };

    let Some(idx) = repl_idx else {
        return;
    };
    let font = &state.fonts[idx];
    let req_name = unsafe { read_ui_text(name) }.unwrap_or_else(|| font.file_name.clone());
    let Some(new_addr) = build_viethoa_address(font.bytes, &req_name) else {
        return;
    };
    unsafe { (state.assign_string)(out, new_addr.as_ptr()) };
    let kind_name = if kind == 0 {
        "HandedOver"
    } else {
        "LoadedByAMovie"
    };
    log_line(&format!(
        "gfx replaced: {} ({} -> {} bytes, {kind_name})",
        font.file_name,
        font.orig_len,
        font.bytes.len()
    ));
}

// ---------------------------------------------------------------------------
// Pack discovery relative to `rinphetamin-VietHoa.dll` (works in Native & Classic)
// ---------------------------------------------------------------------------

fn dll_directory() -> Option<PathBuf> {
    let hmod = DLL_HMODULE.load(Acquire);
    if hmod == 0 {
        return None;
    }
    let mut buf = vec![0u16; 32768];
    // SAFETY: valid buffer length passed to `GetModuleFileNameW`.
    let len = unsafe { GetModuleFileNameW(hmod as *mut c_void, buf.as_mut_ptr(), buf.len() as u32) }
        as usize;
    if len == 0 || len >= buf.len() {
        return None;
    }
    use std::os::windows::ffi::OsStringExt;
    let path = PathBuf::from(std::ffi::OsString::from_wide(&buf[..len]));
    path.parent().map(Path::to_path_buf)
}

fn collect_packs_from_roots(roots: &[PathBuf]) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut dtx = Vec::new();
    let mut gfx_files = Vec::new();
    for root in roots {
        let text_dir = root.join("text");
        if dtx.is_empty() && text_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&text_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file()
                        && p.extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("dtx"))
                    {
                        dtx.push(p);
                    }
                }
            }
            dtx.sort();
        }
        let movies_dir = root.join("movies");
        if gfx_files.is_empty() && movies_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&movies_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file()
                        && p.extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("gfx"))
                    {
                        gfx_files.push(p);
                    }
                }
            }
            gfx_files.sort();
        }
        if !dtx.is_empty() && !gfx_files.is_empty() {
            break;
        }
    }
    (dtx, gfx_files)
}

fn discover_packs(dll_dir: Option<&Path>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut roots = Vec::new();
    if let Some(custom) = std::env::var_os("LARP_VIETHOA_DIR").filter(|v| !v.is_empty()) {
        roots.push(PathBuf::from(custom));
    }
    if let Some(dir) = dll_dir {
        roots.push(dir.join("RSStudio-VietHoa"));
        roots.push(dir.join("NerverDieTeamViethoa"));
        roots.push(dir.join("viethoa"));
        roots.push(dir.to_path_buf());
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        for base in [Some(exe_dir), exe_dir.parent()].into_iter().flatten() {
            let mods = base.join("mods");
            roots.push(mods.join("RSStudio-VietHoa"));
            roots.push(mods.join("NerverDieTeamViethoa"));
            roots.push(mods.join("viethoa"));
            roots.push(mods);
        }
    }
    collect_packs_from_roots(&roots)
}

// ---------------------------------------------------------------------------
// Universal GTA VI 1.0.2.1 PE image verification & 14-byte detour builder
// ---------------------------------------------------------------------------

fn is_readable_protect(protect: u32) -> bool {
    if protect & (PAGE_GUARD | PAGE_NOACCESS) != 0 {
        return false;
    }
    let low = protect & 0xFF;
    matches!(
        low,
        PAGE_READONLY
            | PAGE_READWRITE
            | PAGE_WRITECOPY
            | PAGE_EXECUTE_READ
            | PAGE_EXECUTE_READWRITE
            | PAGE_EXECUTE_WRITECOPY
    )
}

fn is_readable_range(addr: usize, len: usize) -> bool {
    if addr == 0 || len == 0 {
        return false;
    }
    let Some(end) = addr.checked_add(len) else {
        return false;
    };
    let mut cur = addr;
    while cur < end {
        let mut mbi = MemoryBasicInformation::default();
        // SAFETY: querying current process virtual memory layout.
        let got = unsafe {
            VirtualQuery(
                cur as *const c_void,
                &mut mbi,
                std::mem::size_of::<MemoryBasicInformation>(),
            )
        };
        if got == 0 || mbi.state != MEM_COMMIT || !is_readable_protect(mbi.protect) {
            return false;
        }
        let Some(region_end) = mbi.base_address.checked_add(mbi.region_size) else {
            return false;
        };
        if region_end <= cur {
            return false;
        }
        cur = region_end;
    }
    true
}

fn is_executable_protect(protect: u32) -> bool {
    if protect & (PAGE_GUARD | PAGE_NOACCESS) != 0 {
        return false;
    }
    let low = protect & 0xFF;
    matches!(
        low,
        PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY
    )
}

fn is_executable_range(addr: usize, len: usize) -> bool {
    let mut mbi = MemoryBasicInformation::default();
    let got = unsafe {
        VirtualQuery(
            addr as *const c_void,
            &mut mbi,
            std::mem::size_of::<MemoryBasicInformation>(),
        )
    };
    got != 0
        && mbi.state == MEM_COMMIT
        && is_executable_protect(mbi.protect)
        && mbi
            .base_address
            .checked_add(mbi.region_size)
            .is_some_and(|end| addr.checked_add(len).is_some_and(|need| need <= end))
}

/// Pure PE header check on a header slice (unit-testable on raw binary bytes).
fn check_title_pe_header(header: &[u8]) -> Option<u32> {
    if header.get(..2)? != b"MZ" {
        return None;
    }
    let e_lfanew = u32::from_le_bytes(header.get(0x3C..0x40)?.try_into().ok()?) as usize;
    if !(0x40..=0x800).contains(&e_lfanew) {
        return None;
    }
    if header.get(e_lfanew..e_lfanew + 4)? != b"PE\0\0" {
        return None;
    }
    let machine = u16::from_le_bytes(header.get(e_lfanew + 4..e_lfanew + 6)?.try_into().ok()?);
    let timestamp = u32::from_le_bytes(header.get(e_lfanew + 8..e_lfanew + 12)?.try_into().ok()?);
    let opt_magic = u16::from_le_bytes(header.get(e_lfanew + 24..e_lfanew + 26)?.try_into().ok()?);
    let size_of_image =
        u32::from_le_bytes(header.get(e_lfanew + 80..e_lfanew + 84)?.try_into().ok()?);
    if machine != 0x8664
        || timestamp != build_1_0_2_1::PE_TIMESTAMP
        || opt_magic != 0x020B
        || size_of_image < build_1_0_2_1::MIN_SIZE_OF_IMAGE
    {
        return None;
    }
    Some(size_of_image)
}

/// Verifies `base` is the mapped AND relocated GTA VI 1.0.2.1 title image.
fn title_image_ready(base: usize) -> bool {
    if base == 0 || (base & 0xFFF) != 0 || !is_readable_range(base, 0x1000) {
        return false;
    }
    // SAFETY: `base..base + 0x1000` was just verified committed & readable.
    let header = unsafe { std::slice::from_raw_parts(base as *const u8, 0x1000) };
    if check_title_pe_header(header).is_none() {
        return false;
    }
    let Some(vtable_slot) = base.checked_add(build_1_0_2_1::TEXT_VTABLE_SLOT_RVA) else {
        return false;
    };
    if !is_readable_range(vtable_slot, 8) {
        return false;
    }
    // SAFETY: `vtable_slot..vtable_slot + 8` verified committed & readable.
    let ptr = unsafe { (vtable_slot as *const usize).read_unaligned() };
    ptr == base.wrapping_add(build_1_0_2_1::TEXT_VTABLE_TARGET_RVA)
}

fn find_relocated_title_image() -> Option<usize> {
    // 1. R&S Studio Native / Hustler: main EXE itself is the title image.
    let main_exe = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
    if title_image_ready(main_exe) {
        return Some(main_exe);
    }

    // 2. R&S Studio Classic / Vodka: scan committed allocation roots in user-mode VA space.
    let mut addr: usize = 0x1_0000;
    const MAX_USER_VA: usize = 0x7FFF_FFFF_0000;
    while addr < MAX_USER_VA {
        let mut mbi = MemoryBasicInformation::default();
        let got = unsafe {
            VirtualQuery(
                addr as *const c_void,
                &mut mbi,
                std::mem::size_of::<MemoryBasicInformation>(),
            )
        };
        if got == 0 || mbi.region_size == 0 {
            break;
        }
        if mbi.state == MEM_COMMIT
            && mbi.base_address == mbi.allocation_base
            && mbi.region_size >= 0x1000
            && is_readable_protect(mbi.protect)
            && title_image_ready(mbi.base_address)
        {
            return Some(mbi.base_address);
        }
        let Some(next) = mbi.base_address.checked_add(mbi.region_size) else {
            break;
        };
        if next <= addr {
            break;
        }
        addr = next;
    }
    None
}

fn encode_abs_jmp14(target: usize) -> [u8; 14] {
    let mut patch = [0u8; 14];
    patch[0] = 0xFF;
    patch[1] = 0x25;
    // patch[2..6] = 0x00000000 (RIP-relative displacement 0 -> qword immediately following)
    patch[6..14].copy_from_slice(&(target as u64).to_le_bytes());
    patch
}

unsafe fn patch_code14(addr: usize, bytes: &[u8; 14]) -> Result<(), String> {
    let mut old = 0u32;
    if unsafe { VirtualProtect(addr as *const c_void, 14, PAGE_EXECUTE_READWRITE, &mut old) } == 0
    {
        return Err(format!("VirtualProtect({addr:#x}, RWX) failed"));
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), addr as *mut u8, 14);
    }
    let mut ignored = 0u32;
    let _ = unsafe { VirtualProtect(addr as *const c_void, 14, old, &mut ignored) };
    let _ = unsafe { FlushInstructionCache(GetCurrentProcess(), addr as *const c_void, 14) };
    Ok(())
}

unsafe fn install_detour14(
    target_addr: usize,
    expected_prologue: &[u8; 14],
    hook_addr: usize,
    orig_out: &AtomicUsize,
) -> Result<(), String> {
    if !is_executable_range(target_addr, 14) {
        return Err(format!("{target_addr:#x} is not in committed executable memory"));
    }
    let actual = unsafe { std::slice::from_raw_parts(target_addr as *const u8, 14) };
    if actual != expected_prologue {
        return Err(format!(
            "prologue mismatch at {target_addr:#x}: got {actual:02x?}, expected {expected_prologue:02x?}"
        ));
    }

    let tramp = unsafe {
        VirtualAlloc(
            std::ptr::null(),
            32,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_EXECUTE_READWRITE,
        )
    } as *mut u8;
    if tramp.is_null() {
        return Err("VirtualAlloc for 32-byte trampoline failed".into());
    }

    let back_jmp = encode_abs_jmp14(target_addr.wrapping_add(14));
    unsafe {
        std::ptr::copy_nonoverlapping(expected_prologue.as_ptr(), tramp, 14);
        std::ptr::copy_nonoverlapping(back_jmp.as_ptr(), tramp.add(14), 14);
        std::ptr::write_bytes(tramp.add(28), 0xCC, 4);
    }

    let mut old_tramp = 0u32;
    if unsafe { VirtualProtect(tramp.cast(), 32, PAGE_EXECUTE_READ, &mut old_tramp) } == 0 {
        return Err("VirtualProtect(trampoline, RX) failed".into());
    }
    let _ = unsafe { FlushInstructionCache(GetCurrentProcess(), tramp.cast(), 32) };

    // Publish trampoline BEFORE patching target entry bytes.
    orig_out.store(tramp as usize, Release);
    let entry_jmp = encode_abs_jmp14(hook_addr);
    unsafe { patch_code14(target_addr, &entry_jmp) }
}

unsafe fn write_pointer_slot(slot_addr: usize, value: usize) -> Result<(), String> {
    let mut old = 0u32;
    if unsafe { VirtualProtect(slot_addr as *const c_void, 8, PAGE_READWRITE, &mut old) } == 0 {
        return Err(format!("VirtualProtect({slot_addr:#x}, RW) failed"));
    }
    unsafe { (slot_addr as *mut usize).write_volatile(value) };
    let mut ignored = 0u32;
    let _ = unsafe { VirtualProtect(slot_addr as *const c_void, 8, old, &mut ignored) };
    Ok(())
}

// ---------------------------------------------------------------------------
// 1-Shot `mainCRTStartup` Gate (`base + 0x056A1EC8`)
// ---------------------------------------------------------------------------

struct SavedPrologue(UnsafeCell<[u8; 14]>);
unsafe impl Sync for SavedPrologue {}

static DLL_HMODULE: AtomicUsize = AtomicUsize::new(0);
static TITLE_BASE: AtomicUsize = AtomicUsize::new(0);
/// 0 = unarmed, 1 = arming, 2 = armed, 3 = failed.
static GATE_STATE: AtomicU8 = AtomicU8::new(0);
static GATE_RESTORED: AtomicBool = AtomicBool::new(false);
static HOOKS_INSTALLED: AtomicBool = AtomicBool::new(false);
static SAVED_ENTRY_BYTES: SavedPrologue = SavedPrologue(UnsafeCell::new([0u8; 14]));

/// Loader-lock-safe: zero heap allocations, zero file I/O, zero std locks.
unsafe fn try_arm_entry_gate(base: usize) -> bool {
    if GATE_STATE.compare_exchange(0, 1, AcqRel, Acquire).is_err() {
        return GATE_STATE.load(Acquire) == 2;
    }
    let entry_addr = base.wrapping_add(build_1_0_2_1::TITLE_ENTRY_RVA);
    if !is_executable_range(entry_addr, 14) {
        GATE_STATE.store(3, Release);
        return false;
    }
    let actual = unsafe { std::slice::from_raw_parts(entry_addr as *const u8, 14) };
    if actual != build_1_0_2_1::TITLE_ENTRY_PROLOGUE {
        GATE_STATE.store(3, Release);
        return false;
    }

    unsafe {
        (*SAVED_ENTRY_BYTES.0.get()).copy_from_slice(&build_1_0_2_1::TITLE_ENTRY_PROLOGUE);
    }
    TITLE_BASE.store(base, Release);

    let jmp = encode_abs_jmp14(title_entry_gate as *const () as usize);
    let mut old = 0u32;
    if unsafe { VirtualProtect(entry_addr as *const c_void, 14, PAGE_EXECUTE_READWRITE, &mut old) }
        == 0
    {
        GATE_STATE.store(3, Release);
        return false;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(jmp.as_ptr(), entry_addr as *mut u8, 14);
    }
    let mut ignored = 0u32;
    let _ = unsafe { VirtualProtect(entry_addr as *const c_void, 14, old, &mut ignored) };
    let _ = unsafe { FlushInstructionCache(GetCurrentProcess(), entry_addr as *const c_void, 14) };

    GATE_STATE.store(2, Release);
    true
}

fn format_entry_log(base: usize, dll_dir: Option<&Path>, session: Option<&str>) -> String {
    let dir_str = dll_dir
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "<unknown>".into());
    match session.map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) => format!(
            "R&S Studio VietHoa Loader by rinphetamin v1.0.0 entered at title base {base:#x} (session={id}, dll_dir={dir_str})"
        ),
        None => format!(
            "R&S Studio VietHoa Loader by rinphetamin v1.0.0 entered at title base {base:#x} (dll_dir={dir_str})"
        ),
    }
}

unsafe fn install_viethoa_hooks(base: usize) -> Result<(), String> {
    if HOOKS_INSTALLED
        .compare_exchange(false, true, AcqRel, Acquire)
        .is_err()
    {
        return Ok(());
    }

    let dll_dir = dll_directory();
    init_logger(dll_dir.as_deref());
    let session = std::env::var("RS_PLAY_SESSION").ok();
    log_line(&format_entry_log(base, dll_dir.as_deref(), session.as_deref()));

    if std::env::var("LARP_VIETHOA")
        .is_ok_and(|v| v.trim() == "0" || v.trim().eq_ignore_ascii_case("off"))
    {
        log_line("disabled via LARP_VIETHOA=0");
        return Ok(());
    }

    let (dtx_paths, gfx_paths) = discover_packs(dll_dir.as_deref());
    if dtx_paths.is_empty() && gfx_paths.is_empty() {
        log_line("no .dtx or .gfx packs found under mods\\RSStudio-VietHoa");
        return Ok(());
    }

    // 1. Install `LookupInTable` text hook (`RVA 0x004FFE10`).
    if !dtx_paths.is_empty() {
        let vtable_slot = base.wrapping_add(build_1_0_2_1::TEXT_VTABLE_SLOT_RVA);
        let vtable_ptr = unsafe { (vtable_slot as *const usize).read_unaligned() };
        let expected = base.wrapping_add(build_1_0_2_1::TEXT_VTABLE_TARGET_RVA);
        if vtable_ptr != expected {
            log_line(&format!(
                "text hook skipped: vtable[1] at {vtable_slot:#x} is {vtable_ptr:#x}, expected {expected:#x}"
            ));
        } else {
            let vtable_addr = base.wrapping_add(build_1_0_2_1::TEXT_VTABLE_BASE_RVA);
            let pack = TextPack::from_files(&dtx_paths, vtable_addr)?;
            let summary = (
                pack.tables,
                pack.strings,
                pack.guarded,
                pack.by_key.len(),
                pack.collisions,
            );
            if TEXT_PACK.set(pack).is_err() {
                return Err("TEXT_PACK already initialized".into());
            }
            let lookup_addr = base.wrapping_add(build_1_0_2_1::LOOKUP_IN_TABLE_RVA);
            unsafe {
                install_detour14(
                    lookup_addr,
                    &build_1_0_2_1::LOOKUP_PROLOGUE,
                    lookup_hook as LookupFn as usize,
                    &ORIG_LOOKUP,
                )?;
            }
            log_line(&format!(
                "text hook installed at {lookup_addr:#x}: files={}, tables={}, strings={}, guarded={}, unique_keys={}, collisions={}",
                dtx_paths.len(),
                summary.0,
                summary.1,
                summary.2,
                summary.3,
                summary.4
            ));
        }
    }

    // 2. Chain Scaleform `.gfx` font replacement on `MOVIE_ADDRESS_BUILDER` (`RVA 0x062F3388`).
    if !gfx_paths.is_empty() {
        let fonts = load_gfx_fonts(&gfx_paths);
        if !fonts.is_empty() {
            let assign_addr = base.wrapping_add(build_1_0_2_1::STRING_ASSIGN_RVA);
            if !is_executable_range(assign_addr, 16) {
                return Err(format!(
                    "UiString::assign at {assign_addr:#x} is not executable"
                ));
            }
            let slot_addr = base.wrapping_add(build_1_0_2_1::MOVIE_ADDRESS_BUILDER_RVA);
            if !is_readable_range(slot_addr, 8) {
                return Err(format!(
                    "MOVIE_ADDRESS_BUILDER at {slot_addr:#x} is not readable"
                ));
            }
            let prev_addr = unsafe { (slot_addr as *const usize).read_unaligned() };
            if prev_addr == 0 {
                return Err("MOVIE_ADDRESS_BUILDER pointer is null".into());
            }
            if prev_addr != movie_address_hook as BuildAddress as usize {
                let font_count = fonts.len();
                let state = unsafe {
                    GfxHookState {
                        prev_builder: std::mem::transmute::<usize, BuildAddress>(prev_addr),
                        assign_string: std::mem::transmute::<usize, AssignString>(assign_addr),
                        fonts,
                        remembered: Mutex::new(Vec::new()),
                    }
                };
                if GFX_STATE.set(state).is_err() {
                    return Err("GFX_STATE already initialized".into());
                }
                unsafe { write_pointer_slot(slot_addr, movie_address_hook as BuildAddress as usize)? };
                log_line(&format!(
                    "gfx hook chained on MOVIE_ADDRESS_BUILDER ({slot_addr:#x}, prev={prev_addr:#x}): {font_count} .gfx font(s) active"
                ));
            }
        }
    }

    Ok(())
}

/// 1-shot gate executed on the main title thread right before `mainCRTStartup` runs.
unsafe extern "system" fn title_entry_gate(
    rcx: usize,
    rdx: usize,
    r8: usize,
    r9: usize,
) -> usize {
    let base = TITLE_BASE.load(Acquire);
    let entry_addr = base.wrapping_add(build_1_0_2_1::TITLE_ENTRY_RVA);

    if GATE_RESTORED
        .compare_exchange(false, true, AcqRel, Acquire)
        .is_ok()
    {
        let saved = unsafe { *SAVED_ENTRY_BYTES.0.get() };
        let _ = unsafe { patch_code14(entry_addr, &saved) };
    }

    let _ = std::panic::catch_unwind(|| {
        if let Err(err) = unsafe { install_viethoa_hooks(base) } {
            log_line(&format!("ERROR installing hooks: {err}"));
        }
    });

    type TitleEntryFn = unsafe extern "system" fn(usize, usize, usize, usize) -> usize;
    // SAFETY: `entry_addr` has its original 14-byte prologue restored and icache flushed.
    let orig_entry: TitleEntryFn = unsafe { std::mem::transmute(entry_addr) };
    unsafe { orig_entry(rcx, rdx, r8, r9) }
}

/// Fallback background watcher only used if a Classic runner loads mods before mapping the title DLL.
unsafe extern "system" fn deferred_watcher_thread(_param: *mut c_void) -> u32 {
    // Poll up to 120 seconds (60,000 * 2 ms).
    for _ in 0..60_000 {
        if GATE_STATE.load(Acquire) == 2 {
            return 0;
        }
        if let Some(base) = find_relocated_title_image() {
            let _ = unsafe { try_arm_entry_gate(base) };
            return 0;
        }
        unsafe { Sleep(2) };
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllMain(
    hinst_dll: *mut c_void,
    fdw_reason: u32,
    _lpv_reserved: *mut c_void,
) -> i32 {
    if fdw_reason == DLL_PROCESS_ATTACH {
        DLL_HMODULE.store(hinst_dll as usize, Release);
        let _ = unsafe { DisableThreadLibraryCalls(hinst_dll) };

        // Fast synchronous path: in R&S Studio Native (`native\rinphetamin.exe`) AND R&S Studio Classic
        // (`deferred_mods.load()`), the relocated title image is already mapped when `DllMain` runs.
        if let Some(base) = find_relocated_title_image() {
            let _ = unsafe { try_arm_entry_gate(base) };
        } else {
            // Fallback for early-mod runners (e.g. legacy Vodka): poll until title DLL is mapped.
            let handle = unsafe {
                CreateThread(
                    std::ptr::null(),
                    0,
                    deferred_watcher_thread,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                )
            };
            if !handle.is_null() {
                let _ = unsafe { CloseHandle(handle) };
            }
        }
    }
    1
}

// ---------------------------------------------------------------------------
// Isolated Unit & Ground-Truth Binary Verification Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gfx_filename_spec_and_fnv1a64() {
        assert_eq!(
            parse_gfx_spec("926563-1ad215aec65fc7a5.gfx"),
            Some((926_563, 0x1ad2_15ae_c65f_c7a5))
        );
        assert_eq!(parse_gfx_spec("bad.gfx"), None);
        assert_eq!(parse_gfx_spec("926563-1234.gfx"), None);
        assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn parses_dtxt0002_with_collision_guard() {
        let mut pack = Vec::new();
        pack.extend_from_slice(MAGIC_V2);
        let mut body = Vec::new();
        for (orig, trans) in [
            (b"Hello".as_slice(), "Xin chào".as_bytes()),
            (b"World".as_slice(), "Thế giới".as_bytes()),
        ] {
            body.extend_from_slice(&0x1122_3344u32.to_le_bytes());
            body.extend_from_slice(&(orig.len() as u32).to_le_bytes());
            body.extend_from_slice(&(trans.len() as u32).to_le_bytes());
            body.extend_from_slice(orig);
            body.extend_from_slice(trans);
        }
        pack.extend_from_slice(&1u64.to_le_bytes());
        pack.extend_from_slice(&2u32.to_le_bytes());
        pack.extend_from_slice(&(body.len() as u32).to_le_bytes());
        pack.extend_from_slice(&body);

        let dir = std::env::temp_dir().join(format!("rsstudio-viethoa-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("sample.dtx");
        std::fs::write(&file, &pack).unwrap();
        let vtable_mock = 0x1_4650_1A20usize;
        let loaded = TextPack::from_files(&[file], vtable_mock).unwrap();
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(
            (
                loaded.tables,
                loaded.strings,
                loaded.guarded,
                loaded.by_key.len(),
                loaded.collisions
            ),
            (1, 2, 2, 1, 1)
        );
        let e1 = loaded
            .lookup_entry(0x1122_3344, b"Hello")
            .expect("Hello matched");
        let e2 = loaded
            .lookup_entry(0x1122_3344, b"World")
            .expect("World matched");
        assert!(loaded.lookup_entry(0x1122_3344, b"Other").is_none());
        assert_eq!(e1.vtable, vtable_mock);
        assert_eq!(e2.vtable, vtable_mock);
        unsafe {
            assert_eq!(CStr::from_ptr(e1.text).to_str().unwrap(), "Xin chào");
            assert_eq!(CStr::from_ptr(e2.text).to_str().unwrap(), "Thế giới");
        }
    }

    #[test]
    fn verifies_rsstudio_viethoa_packs_and_rinphetamin_branding() {
        let mods_dir = common::runtime().join("mods/NerverDieTeamViethoa");
        let (dtx, gfx_files) = discover_packs(Some(&mods_dir));
        assert_eq!(dtx.len(), 3, "expected 3 .dtx packs in rs-studio-win64\\mods\\NerverDieTeamViethoa\\text");
        assert_eq!(gfx_files.len(), 1, "expected 1 .gfx font in rs-studio-win64\\mods\\NerverDieTeamViethoa\\movies");

        let pack = TextPack::from_files(&dtx, 0x1_4650_1A20).expect("valid NeverDie .dtx packs");
        assert_eq!(pack.tables, 2347);
        assert_eq!(pack.strings, 579_495);
        assert_eq!(pack.guarded, 579_495);
        assert_eq!(pack.by_key.len(), 579_458);
        assert_eq!(pack.collisions, 37);

        // Verify Rin's custom tag (`by rinphetamin`) is present and NeverDie Discord ads are gone.
        let arena_str = String::from_utf8_lossy(&pack._trans_arena);
        assert!(
            arena_str.contains("by rinphetamin"),
            "custom 'by rinphetamin' branding must exist in R&S Studio's data.dtx"
        );
        assert!(
            !arena_str.to_ascii_lowercase().contains("discord.gg"),
            "Discord ad link must not exist in R&S Studio's data.dtx"
        );

        let fonts = load_gfx_fonts(&gfx_files);
        assert_eq!(fonts.len(), 1);
        assert_eq!(fonts[0].orig_len, 926_563);
        assert_eq!(fonts[0].orig_hash, 0x1ad2_15ae_c65f_c7a5);
        assert_eq!(fonts[0].bytes.len(), 1_341_666);
    }

    #[test]
    fn verifies_overhauled_rsstudio_viethoa_packs() {
        let mods_dir = common::runtime().join("packages/viethoa");
        let (dtx, gfx_files) = discover_packs(Some(&mods_dir));
        assert_eq!(dtx.len(), 3, "expected 3 .dtx packs in RSStudio-VietHoa\\text");
        assert_eq!(gfx_files.len(), 1, "expected 1 .gfx font in RSStudio-VietHoa\\movies");

        let pack = TextPack::from_files(&dtx, 0x1_4650_1A20).expect("valid RSStudio-VietHoa .dtx packs");
        assert_eq!(pack.tables, 2347);
        assert_eq!(pack.strings, 579_495);
        assert_eq!(pack.guarded, 579_495);
        assert_eq!(pack.by_key.len(), 579_458);
        assert_eq!(pack.collisions, 37);

        let arena_str = String::from_utf8_lossy(&pack._trans_arena);
        assert!(
            arena_str.contains("by rinphetamin"),
            "custom 'by rinphetamin' branding must exist in RSStudio-VietHoa data.dtx"
        );
        assert!(
            !arena_str.to_ascii_lowercase().contains("discord.gg"),
            "Discord ad link must not exist in RSStudio-VietHoa data.dtx"
        );

        let fonts = load_gfx_fonts(&gfx_files);
        assert_eq!(fonts.len(), 1);
        assert_eq!(fonts[0].orig_len, 926_563);
        assert_eq!(fonts[0].orig_hash, 0x1ad2_15ae_c65f_c7a5);
        assert_eq!(fonts[0].bytes.len(), 1_341_666);
    }

    #[test]
    fn verifies_native_rsstudio_exe_pe_header_and_hook_prologues() {
        let exe_path = common::runtime().join("native/rinphetamin.exe");
        let bytes = std::fs::read(exe_path).expect("native\\rinphetamin.exe must exist");

        let size_of_image = check_title_pe_header(&bytes[..0x1000])
            .expect("native\\rinphetamin.exe must match GTA VI 1.0.2.1 PE signature");
        assert_eq!(size_of_image, 0x0B07_3000);

        let e_lfanew = u32::from_le_bytes(bytes[0x3C..0x40].try_into().unwrap()) as usize;
        let num_sec = u16::from_le_bytes(bytes[e_lfanew + 6..e_lfanew + 8].try_into().unwrap()) as usize;
        let opt_size = u16::from_le_bytes(bytes[e_lfanew + 20..e_lfanew + 22].try_into().unwrap()) as usize;
        let sec_off = e_lfanew + 24 + opt_size;

        let rva_to_fo = |rva: usize| -> usize {
            for i in 0..num_sec {
                let o = sec_off + i * 40;
                let vs = u32::from_le_bytes(bytes[o + 8..o + 12].try_into().unwrap()) as usize;
                let va = u32::from_le_bytes(bytes[o + 12..o + 16].try_into().unwrap()) as usize;
                let raw = u32::from_le_bytes(bytes[o + 20..o + 24].try_into().unwrap()) as usize;
                if rva >= va && rva < va + vs {
                    return raw + (rva - va);
                }
            }
            panic!("RVA {rva:#x} not mapped in sections");
        };

        let entry_fo = rva_to_fo(build_1_0_2_1::TITLE_ENTRY_RVA);
        assert_eq!(
            &bytes[entry_fo..entry_fo + 14],
            &build_1_0_2_1::TITLE_ENTRY_PROLOGUE,
            "mainCRTStartup prologue mismatch"
        );

        let lookup_fo = rva_to_fo(build_1_0_2_1::LOOKUP_IN_TABLE_RVA);
        assert_eq!(
            &bytes[lookup_fo..lookup_fo + 14],
            &build_1_0_2_1::LOOKUP_PROLOGUE,
            "LookupInTable prologue mismatch"
        );

        let vtable_fo = rva_to_fo(build_1_0_2_1::TEXT_VTABLE_SLOT_RVA);
        let on_disk_ptr = u64::from_le_bytes(bytes[vtable_fo..vtable_fo + 8].try_into().unwrap());
        assert_eq!(
            on_disk_ptr,
            0x1_4000_0000 + build_1_0_2_1::TEXT_VTABLE_TARGET_RVA as u64,
            "CSimpleTextEntry vtable[1] on-disk VA mismatch"
        );
    }

    #[test]
    fn verifies_14_byte_trampoline_detour_roundtrip_execution() {
        // Test real x64 execution of `install_detour14` on an executable page!
        // Simulated function:
        //   56                   push rsi
        //   48 83 EC 20          sub rsp, 0x20
        //   89 C8                mov eax, ecx
        //   F7 D0                not eax
        //   A9 FF FF 3F 00       test eax, 0x3fffff   ; <-- 14 bytes (exact LOOKUP_PROLOGUE!)
        //   48 83 C4 20          add rsp, 0x20
        //   5E                   pop rsi
        //   8D 04 11             lea eax, [rcx + rdx]
        //   C3                   ret
        const CODE: &[u8] = &[
            0x56, 0x48, 0x83, 0xEC, 0x20, 0x89, 0xC8, 0xF7, 0xD0, 0xA9, 0xFF, 0xFF, 0x3F, 0x00,
            0x48, 0x83, 0xC4, 0x20, 0x5E, 0x8D, 0x04, 0x11, 0xC3,
        ];
        static TRAMP: AtomicUsize = AtomicUsize::new(0);
        unsafe extern "system" fn hook_add(a: u32, b: u32) -> u32 {
            let orig: unsafe extern "system" fn(u32, u32) -> u32 =
                unsafe { std::mem::transmute(TRAMP.load(Acquire)) };
            unsafe { orig(a, b) + 1000 }
        }

        let page = unsafe {
            VirtualAlloc(
                std::ptr::null(),
                4096,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_EXECUTE_READWRITE,
            )
        } as *mut u8;
        assert!(!page.is_null());
        unsafe {
            std::ptr::copy_nonoverlapping(CODE.as_ptr(), page, CODE.len());
            let mut old = 0u32;
            assert_ne!(VirtualProtect(page.cast(), 4096, PAGE_EXECUTE_READ, &mut old), 0);
            FlushInstructionCache(GetCurrentProcess(), page.cast(), CODE.len());

            install_detour14(
                page as usize,
                &build_1_0_2_1::LOOKUP_PROLOGUE,
                hook_add as *const () as usize,
                &TRAMP,
            )
            .expect("detour must succeed");

            let f: unsafe extern "system" fn(u32, u32) -> u32 = std::mem::transmute(page);
            assert_eq!(f(17, 25), 1042);
        }
    }

    #[test]
    fn formats_entry_log_with_optional_session_tag() {
        let with_id = format_entry_log(0x140000000, None, Some("deadbeef"));
        assert!(with_id.contains("session=deadbeef"), "{with_id}");
        let without_id = format_entry_log(0x140000000, None, Some("   "));
        assert!(!without_id.contains("session="), "{without_id}");
    }
}
