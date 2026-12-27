use std::path::PathBuf;
use std::{fs, io, io::ErrorKind, path::Path};

use common_path::common_path_all;
use log::warn;

fn is_unexpanded_glob(path: &Path) -> bool {
    if !looks_like_glob(path) {
        return false;
    }

    // Only hit the filesystem when `*` or `?` is present.
    // `symlink_metadata` is a single `lstat` (no symlink chasing),
    // so broken symlinks named `link*` still count as existing entries.
    matches!(
        path.symlink_metadata(),
        Err(err) if matches!(err.kind(), ErrorKind::NotFound | ErrorKind::InvalidInput)
    )
}

fn looks_like_glob(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.contains('*') || s.contains('?')
}

pub fn rm_unexpanded_globs(inputs: &Vec<PathBuf>) -> Vec<PathBuf> {
    inputs
        .iter()
        .filter(|input| {
            if is_unexpanded_glob(input) {
                warn!(
                    "Unexpanded glob pattern detected in input: \"{}\". Skipping.",
                    input.display()
                );
                false
            } else {
                true
            }
        })
        .cloned()
        .collect()
}

pub fn get_base_dir(inputs: &[PathBuf]) -> PathBuf {
    let base_dir = if inputs.len() == 1 {
        inputs[0].parent().unwrap_or(Path::new("/")).to_path_buf()
    } else {
        let common = common_path_all(inputs.iter().map(|p| p.as_path()))
            .unwrap_or(PathBuf::from("/"));
        common.parent().unwrap_or(Path::new("/")).to_path_buf()
    };
    base_dir
}

/// To be used in contexts where  we want to deduplicate any given paths
/// before and after expanding via the find-by-extensions operation.
pub fn find_deduped_by_exts(
    mut inputs: Vec<PathBuf>,
    recurse: bool,
    exts: &[&str],
) -> Result<Vec<PathBuf>, String> {
    inputs.sort();
    inputs.dedup();

    let mut expanded_paths = find_by_exts(&inputs, recurse, exts)
        .map_err(|e| format!("Error finding specified files: {e}"))?;

    expanded_paths.sort();
    expanded_paths.dedup();

    Ok(expanded_paths)
}

pub fn find_by_exts(
    paths: &[PathBuf],
    recurse: bool,
    exts: &[&str],
) -> io::Result<Vec<PathBuf>> {
    let mut file_paths = Vec::new();
    for path in paths {
        if path.is_dir() {
            if recurse {
                // Recurse into all directory entries
                let entries: Vec<PathBuf> = fs::read_dir(path)?
                    .filter_map(|e| e.ok().map(|d| d.path()))
                    .collect();
                file_paths.extend(find_by_exts(&entries, recurse, exts)?);
            } else {
                // Non-recursive: include only top-level files that match the specified extensions
                for entry in fs::read_dir(path)? {
                    let entry_path = entry?.path();
                    if entry_path.is_file()
                        && file_matches_exts(&entry_path, exts)
                    {
                        file_paths
                            .push(entry_path.canonicalize()?.clone());
                    }
                }
            }
        } else if path.is_file() && file_matches_exts(path, exts) {
            // Single push site for matching files
            file_paths.push(path.canonicalize()?.clone());
        }
    }

    Ok(file_paths)
}

pub fn file_matches_exts(path: &PathBuf, exts: &[&str]) -> bool {
    if path.is_file()
        && let Some(ext) = path.extension()
        && let ext_lower = ext.to_ascii_lowercase().to_string_lossy()
        && exts.contains(&ext_lower.as_ref())
    {
        return true;
    }
    false
}
