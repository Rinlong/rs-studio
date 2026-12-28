//! End-to-end Win32 integration test with a private copy of the deployed DLL and translation pack.
mod common;

use std::ffi::{CStr, c_char, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

const MEM_COMMIT: u32 = 0x1000;
const MEM_RESERVE: u32 = 0x2000;
const MEM_RELEASE: u32 = 0x8000;
const PAGE_READWRITE: u32 = 0x04;
const PAGE_EXECUTE_READ: u32 = 0x20;
const PAGE_EXECUTE_READWRITE: u32 = 0x40;

#[repr(C)]
struct SimpleTextEntry {
    vtable: usize,
    text: *const c_char,
}

use std::sync::atomic::{AtomicUsize, Ordering};

static mut MOCK_ORIG_ENTRY: SimpleTextEntry = SimpleTextEntry {
    vtable: 0,
    text: std::ptr::null(),
};
static MOCK_ENTRY_CALLED: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn mock_title_body(rcx: usize, rdx: usize, _r8: usize, _r9: usize) -> usize {
    MOCK_ENTRY_CALLED.fetch_add(1, Ordering::SeqCst);
    rcx.wrapping_add(rdx)
}

unsafe extern "system" fn mock_prev_builder(
    _this: *mut c_void,
    _out: *mut usize,
    _loc: *const c_void,
) {
}

#[link(name = "kernel32")]
unsafe extern "system" {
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
    fn VirtualFree(lpaddress: *mut c_void, dwsize: usize, dwfreetype: u32) -> i32;
    fn LoadLibraryW(lpfilename: *const u16) -> *mut c_void;
    fn FreeLibrary(hlibmodule: *mut c_void) -> i32;
}

/// Reads the very first `(key, orig_bytes, trans_str)` entry from `data.dtx` to test live lookup!
fn read_first_dtx_entry(path: &Path) -> (u32, Vec<u8>, String) {
    let bytes = std::fs::read(path).expect("read data.dtx");
    assert_eq!(&bytes[..8], b"DTXT0002");
    // header(8) + table_id(8) + count(4) + payload_bytes(4) = 24
    let key = u32::from_le_bytes(bytes[24..28].try_into().unwrap());
    let olen = u32::from_le_bytes(bytes[28..32].try_into().unwrap()) as usize;
    let tlen = u32::from_le_bytes(bytes[32..36].try_into().unwrap()) as usize;
    let orig = bytes[36..36 + olen].to_vec();
    let trans = String::from_utf8(bytes[36 + olen..36 + olen + tlen].to_vec()).unwrap();
    (key, orig, trans)
}

#[test]
fn load_library_deployed_dll_arms_gate_and_translates_live() {
    let deployed = common::runtime().join("mods");
    let pack = "NerverDieTeamViethoa";
    let mods_dir = std::env::temp_dir().join(format!(
        "rsstudio-viethoa-e2e-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    std::fs::create_dir(&mods_dir).unwrap();
    let dll_path = mods_dir.join("rinphetamin-VietHoa.dll");
    let log_path = mods_dir.join("rinphetamin-VietHoa.log");
    std::fs::copy(deployed.join("rinphetamin-VietHoa.dll"), &dll_path).expect("copy deployed DLL");
    for dir in ["text", "movies"] {
        let dest = mods_dir.join(pack).join(dir);
        std::fs::create_dir_all(&dest).unwrap();
        for file in std::fs::read_dir(deployed.join(pack).join(dir)).unwrap() {
            let file = file.unwrap();
            if file.file_type().unwrap().is_file() {
                std::fs::copy(file.path(), dest.join(file.file_name())).unwrap();
            }
        }
    }
    let dtx_path = mods_dir.join(pack).join("text/data.dtx");

    let (sample_key, mut sample_orig, expected_vi) = read_first_dtx_entry(&dtx_path);
    sample_orig.push(0); // NUL-terminate

    // 1. Reserve a sparse 0x0660_0000-byte mock GTA VI 1.0.2.1 title image in VA space.
    let base = unsafe {
        VirtualAlloc(
            std::ptr::null(),
            0x0660_0000,
            MEM_RESERVE,
            PAGE_READWRITE,
        )
    } as usize;
    assert_ne!(base, 0, "VirtualAlloc reserve failed");

    let commit_page = |rva: usize, prot: u32| {
        let page = (base + rva) & !0xFFF;
        let p = unsafe { VirtualAlloc(page as *const c_void, 0x2000, MEM_COMMIT, prot) };
        assert!(!p.is_null(), "commit page at RVA {rva:#x} failed");
    };

    // Commit PE header, LookupInTable, UiString::assign, mainCRTStartup, MOVIE_ADDRESS_BUILDER, and vtable[1].
    commit_page(0x0000_0000, PAGE_READWRITE);
    commit_page(0x004F_FE10, PAGE_EXECUTE_READWRITE);
    commit_page(0x00EB_BA60, PAGE_EXECUTE_READWRITE);
    commit_page(0x056A_1EC8, PAGE_EXECUTE_READWRITE);
    commit_page(0x062F_3388, PAGE_READWRITE);
    commit_page(0x0650_1A28, PAGE_READWRITE);

    unsafe {
        // Build valid PE32+ x64 header matching GTA VI 1.0.2.1 (`0x6AF783D4`, `SizeOfImage = 0x0B073000`).
        let hdr = std::slice::from_raw_parts_mut(base as *mut u8, 0x1000);
        hdr[0..2].copy_from_slice(b"MZ");
        let e_lfanew = 0x80usize;
        hdr[0x3C..0x40].copy_from_slice(&(e_lfanew as u32).to_le_bytes());
        hdr[e_lfanew..e_lfanew + 4].copy_from_slice(b"PE\0\0");
        hdr[e_lfanew + 4..e_lfanew + 6].copy_from_slice(&0x8664u16.to_le_bytes());
        hdr[e_lfanew + 8..e_lfanew + 12].copy_from_slice(&0x6AF7_83D4u32.to_le_bytes());
        hdr[e_lfanew + 24..e_lfanew + 26].copy_from_slice(&0x020Bu16.to_le_bytes());
        hdr[e_lfanew + 80..e_lfanew + 84].copy_from_slice(&0x0B07_3000u32.to_le_bytes());

        // Relocated CSimpleTextEntry vtable[1] check at `base + 0x06501A28`.
        ((base + 0x0650_1A28) as *mut usize).write(base + 0x0375_6770);

        // Initial MOVIE_ADDRESS_BUILDER pointer at `base + 0x062F3388` (simulating `prompts::hook`).
        ((base + 0x062F_3388) as *mut usize).write(mock_prev_builder as *const () as usize);

        // Mock `UiString::assign` at `base + 0x00EBBA60` (`ret`).
        *((base + 0x00EB_BA60) as *mut u8) = 0xC3;

        // Mock `LookupInTable` at `base + 0x004FFE10`:
        //   14-byte exact prologue: 56 48 83 EC 20 89 C8 F7 D0 A9 FF FF 3F 00
        //   48 83 C4 20          add rsp, 0x20
        //   5E                   pop rsi
        //   48 B8 <u64 &MOCK_ORIG_ENTRY>  mov rax, &MOCK_ORIG_ENTRY
        //   C3                   ret
        MOCK_ORIG_ENTRY.vtable = base + 0x0650_1A20;
        MOCK_ORIG_ENTRY.text = sample_orig.as_ptr().cast::<c_char>();
        let lookup_ptr = (base + 0x004F_FE10) as *mut u8;
        let lookup_prologue: [u8; 14] = [
            0x56, 0x48, 0x83, 0xEC, 0x20, 0x89, 0xC8, 0xF7, 0xD0, 0xA9, 0xFF, 0xFF, 0x3F, 0x00,
        ];
        std::ptr::copy_nonoverlapping(lookup_prologue.as_ptr(), lookup_ptr, 14);
        let entry_ptr_val = (&raw const MOCK_ORIG_ENTRY) as usize as u64;
        let mut tail = Vec::from([0x48u8, 0x83, 0xC4, 0x20, 0x5E, 0x48, 0xB8]);
        tail.extend_from_slice(&entry_ptr_val.to_le_bytes());
        tail.push(0xC3);
        std::ptr::copy_nonoverlapping(tail.as_ptr(), lookup_ptr.add(14), tail.len());

        // Mock `mainCRTStartup` at `base + 0x056A1EC8`:
        //   14-byte exact prologue: 48 83 EC 28 E8 0B 00 00 00 48 83 C4 28 E9
        //   Notice `E8 0B 00 00 00` calls `+9 + 11 = +20`, and `E9 <rel32>` at `+13..+18`!
        //   So put `C3` (`ret`) at `+20` (for `__security_init_cookie`), and make `E9 03 00 00 00`
        //   at `+13..+18` jump to `+21`, where `FF 25 00 00 00 00 <u64 mock_title_body>` runs!
        let crt_ptr = (base + 0x056A_1EC8) as *mut u8;
        let mut crt_code = vec![
            0x48u8, 0x83, 0xEC, 0x28, // +0: sub rsp, 0x28
            0xE8, 0x0B, 0x00, 0x00, 0x00, // +4: call +20
            0x48, 0x83, 0xC4, 0x28, // +9: add rsp, 0x28
            0xE9, 0x03, 0x00, 0x00, 0x00, // +13..18: jmp +21
            0xCC, 0xCC, // +18..20
            0xC3, // +20: ret (from call +20)
            0xFF, 0x25, 0x00, 0x00, 0x00, 0x00, // +21..27: jmp [rip+0]
        ];
        crt_code.extend_from_slice(&(mock_title_body as *const () as usize as u64).to_le_bytes());
        std::ptr::copy_nonoverlapping(crt_code.as_ptr(), crt_ptr, crt_code.len());

        let mut old = 0u32;
        VirtualProtect(((base + 0x004F_FE10) & !0xFFF) as *const c_void, 0x2000, PAGE_EXECUTE_READ, &mut old);
        VirtualProtect(((base + 0x00EB_BA60) & !0xFFF) as *const c_void, 0x2000, PAGE_EXECUTE_READ, &mut old);
        VirtualProtect(((base + 0x056A_1EC8) & !0xFFF) as *const c_void, 0x2000, PAGE_EXECUTE_READ, &mut old);
    }

    // 2. Load the actual deployed `rinphetamin-VietHoa.dll` via Win32 `LoadLibraryW`!
    let wide: Vec<u16> = dll_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let hdll = unsafe { LoadLibraryW(wide.as_ptr()) };
    assert!(!hdll.is_null(), "LoadLibraryW(rinphetamin-VietHoa.dll) failed");

    unsafe {
        // Verify `DllMain` synchronously armed `0x056A1EC8` (`FF 25 00 00 00 00 ...`)
        // while leaving `MOVIE_ADDRESS_BUILDER` (`0x062F3388`) untouched before entry!
        let gate_bytes = std::slice::from_raw_parts((base + 0x056A_1EC8) as *const u8, 6);
        assert_eq!(
            gate_bytes,
            &[0xFF, 0x25, 0x00, 0x00, 0x00, 0x00],
            "entry gate must be armed synchronously in DllMain"
        );
        assert_eq!(
            ((base + 0x062F_3388) as *const usize).read(),
            mock_prev_builder as *const () as usize,
            "MOVIE_ADDRESS_BUILDER must NOT be modified before mainCRTStartup (so prompts::hook succeeds)"
        );

        // 3. Jump into `base + 0x056A1EC8` just like R&S Studio does!
        let entry_fn: unsafe extern "system" fn(usize, usize, usize, usize) -> usize =
            std::mem::transmute(base + 0x056A_1EC8);
        let ret = entry_fn(100, 23, 0, 0);
        assert_eq!(ret, 123, "title_entry_gate must forward args & return value");
        assert_eq!(
            MOCK_ENTRY_CALLED.load(Ordering::SeqCst),
            1,
            "restored mainCRTStartup must run once"
        );

        // Verify `0x056A1EC8` original 14 bytes were restored!
        let restored = std::slice::from_raw_parts((base + 0x056A_1EC8) as *const u8, 14);
        assert_eq!(
            restored,
            &[0x48, 0x83, 0xEC, 0x28, 0xE8, 0x0B, 0x00, 0x00, 0x00, 0x48, 0x83, 0xC4, 0x28, 0xE9],
            "mainCRTStartup prologue must be restored cleanly"
        );

        // Verify `MOVIE_ADDRESS_BUILDER` is now chained!
        let new_builder = ((base + 0x062F_3388) as *const usize).read();
        assert_ne!(
            new_builder,
            mock_prev_builder as *const () as usize,
            "MOVIE_ADDRESS_BUILDER must be chained after entry gate"
        );

        // 4. Call the detoured `LookupInTable` at `base + 0x004FFE10` and verify live Vietnamese translation!
        let lookup_fn: unsafe extern "system" fn(u32, u32) -> *const SimpleTextEntry =
            std::mem::transmute(base + 0x004F_FE10);
        let out_entry = lookup_fn(0, sample_key);
        assert!(!out_entry.is_null());
        assert_eq!((*out_entry).vtable, base + 0x0650_1A20);
        let got_vi = CStr::from_ptr((*out_entry).text).to_str().unwrap();
        assert_eq!(got_vi, expected_vi, "live LookupInTable detour must return exact Vietnamese string");
    }

    // 5. Verify `rinphetamin-VietHoa.log` was written cleanly, print it, then remove test log artifact.
    let log_text = std::fs::read_to_string(&log_path).expect("rinphetamin-VietHoa.log must be created");
    println!("--- E2E rinphetamin-VietHoa.log ---\n{log_text}");
    assert!(log_text.contains("tables=2347, strings=579495"));
    assert!(log_text.contains("1 .gfx font(s) active"));
    assert!(log_text.contains("text hit #1:"));

    unsafe {
        FreeLibrary(hdll);
        VirtualFree(base as *mut c_void, 0, MEM_RELEASE);
    }
    std::fs::remove_dir_all(&mods_dir).expect("clean up isolated test files");
}
