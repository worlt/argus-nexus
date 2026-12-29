//! Strict NTFS 3.1 metadata reader. Never expose device bytes to the UI.
include!("mft/shared.rs");
mod tests;
mod volume;
