use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};

use bzip2::read::BzDecoder;

/// Unpacks a `.tar.bz2` into `dest`, dropping the first path component of each entry.
pub(crate) fn tar_bz2(archive: &Path, dest: &Path) -> io::Result<()> {
    let mut tar = tar::Archive::new(BzDecoder::new(File::open(archive)?));
    fs::create_dir_all(dest)?;
    for entry in tar.entries()? {
        let mut entry = entry?;
        let Some(rel) = stripped(&entry.path()?) else {
            continue;
        };
        let target = dest.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        entry.unpack(&target)?;
    }
    Ok(())
}

fn stripped(path: &Path) -> Option<PathBuf> {
    let mut parts = path.components();
    parts.next()?;
    let rest: PathBuf = parts.collect();
    let safe = rest.components().all(|c| matches!(c, Component::Normal(_)));
    (safe && !rest.as_os_str().is_empty()).then_some(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_first_component_and_rejects_traversal() {
        assert_eq!(
            stripped(Path::new("top/a/b.txt")),
            Some(PathBuf::from("a/b.txt"))
        );
        assert_eq!(stripped(Path::new("top/")), None);
        assert_eq!(stripped(Path::new("top/../x")), None);
    }
}
