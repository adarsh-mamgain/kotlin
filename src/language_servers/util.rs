use std::{fs, io, path::Path};

use zed_extension_api::Result;

pub(super) fn remove_outdated_versions(
    language_server_id: &'static str,
    version_dir: &str,
) -> Result<()> {
    let entries = fs::read_dir(".")
        .and_then(|entries| entries.collect::<io::Result<Vec<_>>>())
        .map_err(|e| format!("failed to list working directory {e}"))?;
    for entry in entries {
        if entry.file_name().to_str().is_none_or(|file_name| {
            file_name.starts_with(language_server_id) && file_name != version_dir
        }) {
            remove_dir_all(&entry.path()).ok();
        }
    }
    Ok(())
}

/// `fs::remove_dir_all` deletes entries while it is still reading the directory. Under WASI on
/// macOS that skips entries in large directories (like the kotlin-lsp `lib` folder), so the final
/// `remove_dir` fails with "Directory not empty" and the old version stays on disk. Reading each
/// directory fully before deleting anything avoids that.
fn remove_dir_all(path: &Path) -> io::Result<()> {
    let entries = fs::read_dir(path)?.collect::<io::Result<Vec<_>>>()?;
    for entry in entries {
        if entry.file_type()?.is_dir() {
            remove_dir_all(&entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    fs::remove_dir(path)
}
