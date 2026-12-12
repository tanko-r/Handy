use std::path::{Component, Path, PathBuf};

/// Local model selections are filenames, confined to Data/text-models.
pub fn resolve(directory: &Path, filename: &str) -> Result<PathBuf, String> {
    let mut parts = Path::new(filename).components();
    if filename.contains(['/', '\\', ':'])
        || !matches!(parts.next(), Some(Component::Normal(_)))
        || parts.next().is_some()
        || !filename.to_ascii_lowercase().ends_with(".gguf")
    {
        return Err("Choose a GGUF filename from Data/text-models".into());
    }
    let path = directory.join(filename);
    if !path.is_file() {
        return Err(format!(
            "Formatting model '{filename}' is missing from Data/text-models"
        ));
    }
    Ok(path)
}

pub fn discover(directory: &Path) -> Result<Vec<String>, String> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.path().is_file() {
            if let Some(name) = entry.file_name().to_str() {
                if resolve(directory, name).is_ok() {
                    files.push(name.to_owned());
                }
            }
        }
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discovers_real_files_and_rejects_paths_and_partial_downloads() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        std::fs::write(root.join("b.gguf"), b"test").unwrap();
        std::fs::write(root.join("a.GGUF"), b"test").unwrap();
        std::fs::write(root.join("c.gguf.partial"), b"test").unwrap();
        std::fs::create_dir(root.join("directory.gguf")).unwrap();
        assert_eq!(discover(root).unwrap(), ["a.GGUF", "b.gguf"]);
        for invalid in [
            "../b.gguf",
            "..\\b.gguf",
            "C:b.gguf",
            "/b.gguf",
            "missing.gguf",
            "directory.gguf",
            "c.gguf.partial",
            "",
        ] {
            assert!(resolve(root, invalid).is_err(), "{invalid}");
        }
        assert!(discover(&root.join("missing")).unwrap().is_empty());
    }
}
