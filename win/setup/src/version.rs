//! The installer's versions as four numbers, as Windows compares files' versions: a release above all of its tests.

/// `x.y.z-test.N` is x.y.z.N, and `x.y.z` is x.y.z.1000; None for any other.
pub fn numbers(version: &str) -> Option<[u32; 4]> {
    let (release, test) = match version.split_once("-test.") {
        Some((release, n)) => (release, n.parse().ok().filter(|n| *n < RELEASE)?),
        None => (version, RELEASE),
    };
    let mut parts = release.split('.').map(|p| p.parse().ok().filter(|_| !p.starts_with('+')));
    let numbers = [parts.next()??, parts.next()??, parts.next()??, test];
    parts.next().is_none().then_some(numbers)
}

const RELEASE: u32 = 1000;

#[cfg(test)]
mod tests {
    use super::*;

    fn text(numbers: [u32; 4]) -> String {
        numbers.map(|n| n.to_string()).join(".")
    }

    #[test]
    fn a_release_comes_after_its_tests_and_before_the_next() {
        let all = ["0.7.9", "0.8.0-test.1", "0.8.0-test.2", "0.8.0-test.999", "0.8.0", "0.8.1-test.1", "0.10.0"];
        let all: Vec<_> = all.iter().map(|v| numbers(v).unwrap()).collect();
        assert!(all.is_sorted_by(|a, b| a < b), "{all:?}");
        assert_eq!(text(all[1]), "0.8.0.1");
        assert_eq!(text(all[4]), "0.8.0.1000");
        for wrong in ["0.8", "0.8.0.1", "0.8.0-test.1000", "0.8.0-beta.1", "0.8.0-test.", "a.b.c", "0.8.+0"] {
            assert_eq!(numbers(wrong), None, "{wrong}");
        }
    }
}
