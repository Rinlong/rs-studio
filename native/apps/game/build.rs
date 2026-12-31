//! Embeds R&S Studio's `icon.ico` into the `rinphetamin-native.exe` binary as a Win32 `.res` resource
//! without adding external build-dependency crates. Only links into the executable target, never the `cdylib`.

use std::path::{Path, PathBuf};

fn read_u16(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn push_res_entry(out: &mut Vec<u8>, res_type: u16, res_name: u16, lang: u16, data: &[u8]) {
    let data_size = data.len() as u32;
    let header_size: u32 = 32;
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&header_size.to_le_bytes());
    // Type: numeric ID (0xFFFF, id)
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_type.to_le_bytes());
    // Name: numeric ID (0xFFFF, id)
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_name.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    out.extend_from_slice(&0x1030u16.to_le_bytes()); // MemoryFlags: MOVEABLE | PURE | DISCARDABLE
    out.extend_from_slice(&lang.to_le_bytes()); // LanguageId
    out.extend_from_slice(&0u32.to_le_bytes()); // Version
    out.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    out.extend_from_slice(data);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn ico_to_res(ico: &[u8]) -> Option<Vec<u8>> {
    if ico.len() < 6 || read_u16(ico, 0)? != 0 || read_u16(ico, 2)? != 1 {
        return None;
    }
    let count = usize::from(read_u16(ico, 4)?);
    if count == 0 || 6 + count * 16 > ico.len() {
        return None;
    }
    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    const LANG_EN_US: u16 = 0x0409;

    // Leading 32-byte null resource header required by MSVC `.res` format.
    let mut out = Vec::with_capacity(32 + ico.len() + count * 64);
    out.extend_from_slice(&0u32.to_le_bytes()); // DataSize
    out.extend_from_slice(&32u32.to_le_bytes()); // HeaderSize
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);

    let mut grp = Vec::with_capacity(6 + count * 14);
    grp.extend_from_slice(&0u16.to_le_bytes());
    grp.extend_from_slice(&1u16.to_le_bytes());
    grp.extend_from_slice(&(count as u16).to_le_bytes());

    for i in 0..count {
        let entry = 6 + i * 16;
        let bytes_in_res = read_u32(ico, entry + 8)? as usize;
        let image_offset = read_u32(ico, entry + 12)? as usize;
        let image = ico.get(image_offset..image_offset.checked_add(bytes_in_res)?)?;
        let id = (i + 1) as u16;
        push_res_entry(&mut out, RT_ICON, id, LANG_EN_US, image);
        grp.extend_from_slice(&ico[entry..entry + 12]);
        grp.extend_from_slice(&id.to_le_bytes());
    }
    push_res_entry(&mut out, RT_GROUP_ICON, 1, LANG_EN_US, &grp);
    Some(out)
}

fn embed_icon(ico_path: &Path, bin_name: &str) {
    println!("cargo:rerun-if-changed={}", ico_path.display());
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }
    let Ok(ico) = std::fs::read(ico_path) else {
        println!("cargo:warning=icon.ico not found at {}", ico_path.display());
        return;
    };
    let Some(res) = ico_to_res(&ico) else {
        println!("cargo:warning=icon.ico at {} could not be parsed", ico_path.display());
        return;
    };
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR")).join("rsstudio-icon.res");
    std::fs::write(&out, res).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
    println!("cargo:rustc-link-arg-bin={bin_name}={}", out.display());
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets CARGO_MANIFEST_DIR"));
    embed_icon(&manifest.join("../../../launcher/src-tauri/icons/icon.ico"), "rinphetamin-native");
}
