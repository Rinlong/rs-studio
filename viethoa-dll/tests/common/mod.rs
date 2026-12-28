use std::path::{Path, PathBuf};

/// A deployed R&S Studio installation, read only. The default matches the local worktree layout.
pub fn runtime() -> PathBuf {
    std::env::var_os("RSSTUDIO_TEST_RUNTIME")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../RS-Studio-Runtime"))
}
