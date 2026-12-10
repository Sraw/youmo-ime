//! youmo-replay through this binding, for the platforms' consistency tests. Exported in every build, as UniFFI's
//! checksums want the same functions in each; a library without the `replay` feature answers that it has none.

#[cfg(not(feature = "replay"))]
const ABSENT: &str = "! replay needs the replay feature\n";

/// A [layer]'s (one of youmo_replay::CASES) [script] over the files under [root]: its transcript.
#[uniffi::export]
pub fn replay(layer: String, script: String, root: String) -> String {
    #[cfg(feature = "replay")]
    return youmo_replay::replay(&layer, &script, std::path::Path::new(&root));
    #[cfg(not(feature = "replay"))]
    {
        let _ = (layer, script, root);
        ABSENT.into()
    }
}

/// Every replay case against its golden file under [root]; the report's last line counts those that failed.
#[uniffi::export]
pub fn replay_check(root: String) -> String {
    #[cfg(feature = "replay")]
    return youmo_replay::check(std::path::Path::new(&root), Some(&crate::replay_doors::IosDoors));
    #[cfg(not(feature = "replay"))]
    {
        let _ = root;
        ABSENT.into()
    }
}
