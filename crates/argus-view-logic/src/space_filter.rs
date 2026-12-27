//! File-type matching for the bounded largest-files view.

/// Match a filename to the extension key used by the space index.
///
/// Files without a usable extension share the empty key. A leading dot does
/// not count as an extension, and unusually long suffixes use the same key.
pub fn matches_extension(name: &str, extension: &str) -> bool {
    let key = name
        .rsplit_once('.')
        .filter(|(base, suffix)| !base.is_empty() && suffix.len() <= 32)
        .map_or("", |(_, suffix)| suffix);
    key.to_lowercase() == extension
}

#[cfg(test)]
mod tests {
    use super::matches_extension;

    #[test]
    fn matches_index_extension_rules() {
        assert!(matches_extension("movie.MP4", "mp4"));
        assert!(matches_extension("README", ""));
        assert!(matches_extension(".gitignore", ""));
        assert!(matches_extension("file.", ""));
        assert!(matches_extension(
            "file.abcdefghijklmnopqrstuvwxyz1234567",
            ""
        ));
        assert!(!matches_extension("movie.mp4", "zip"));
    }
}
