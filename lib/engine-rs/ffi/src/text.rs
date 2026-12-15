//! Text as the engine keeps it, UTF-16 units, crossing as their little-endian bytes: Kotlin reads them back into a
//! String with any lone surrogate kept, which a Rust String could not carry.

use youmo_engine::text::Text;

/// A Kotlin String on the other side (uniffi.toml's custom type).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Utf16(pub Text);

#[cfg(feature = "binding")]
uniffi::custom_type!(Utf16, Vec<u8>, {
    lower: |t| t.0.iter().flat_map(|u| u.to_le_bytes()).collect(),
    try_lift: |b| {
        if !b.len().is_multiple_of(2) {
            return Err(uniffi::deps::anyhow::anyhow!("odd UTF-16 bytes: {}", b.len()));
        }
        Ok(Utf16(b.as_chunks::<2>().0.iter().map(|p| u16::from_le_bytes(*p)).collect()))
    },
});

impl From<Text> for Utf16 {
    fn from(t: Text) -> Self {
        Utf16(t)
    }
}

impl From<&[u16]> for Utf16 {
    fn from(t: &[u16]) -> Self {
        Utf16(t.to_vec())
    }
}

impl From<&str> for Utf16 {
    fn from(s: &str) -> Self {
        Utf16(s.encode_utf16().collect())
    }
}

impl Utf16 {
    pub fn lossy(&self) -> String {
        String::from_utf16_lossy(&self.0)
    }
}

pub fn texts(v: Vec<Text>) -> Vec<Utf16> {
    v.into_iter().map(Utf16).collect()
}

pub fn units(v: Vec<Utf16>) -> Vec<Text> {
    v.into_iter().map(|t| t.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use uniffi::{Lift, Lower};

    // contract: RustConvert.kt's utf16Text/utf16Bytes, UTF-16 LE, a lone surrogate kept
    #[test]
    fn lone_surrogates_cross_both_ways() {
        let t = Utf16(vec![0xd83d, 0x41, 0xde00, 0x4f60]);
        let back = <Utf16 as Lift<crate::UniFfiTag>>::try_lift(<Utf16 as Lower<crate::UniFfiTag>>::lower(t.clone()));
        assert_eq!(back.unwrap(), t);
        let mut written = Vec::new();
        <Utf16 as Lower<crate::UniFfiTag>>::write(t, &mut written);
        assert_eq!(written[4..], [0x3d, 0xd8, 0x41, 0, 0, 0xde, 0x60, 0x4f], "little-endian units after the length");
    }
}
