//! youmo-replay through this binding, for the platforms' consistency tests. Exported in every build, as UniFFI's
//! checksums want the same functions in each; a release library answers that it has none.

#[cfg(not(feature = "debug-seams"))]
const ABSENT: &str = "! replay is in debug and benchmark builds only\n";

/// A [layer]'s (one of youmo_replay::CASES) [script] over the files under [root]: its transcript.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn replay(layer: String, script: String, root: String) -> String {
    #[cfg(feature = "debug-seams")]
    return youmo_replay::replay(&layer, &script, std::path::Path::new(&root));
    #[cfg(not(feature = "debug-seams"))]
    {
        let _ = (layer, script, root);
        ABSENT.into()
    }
}

/// Every replay case against its golden file under [root]; the report's last line counts those that failed.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn replay_check(root: String) -> String {
    #[cfg(feature = "debug-seams")]
    return youmo_replay::check(std::path::Path::new(&root), None);
    #[cfg(not(feature = "debug-seams"))]
    {
        let _ = root;
        ABSENT.into()
    }
}
