//! Kotlin SoundFileTest: key sounds read or refused as Kotlin does, never panicking on a file cut short.
use youmo_scene::parsed::Parsed;
use youmo_scene::theme::sound_file::{self, Format, Info, MAX_BYTES};

/// SoundSamples.kt's hex, read from the Kotlin test source so the bytes are one copy.
fn sample(name: &str) -> Vec<u8> {
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../keyboard-scene/src/commonTest/kotlin/org/fcitx/fcitx5/android/scene/SoundSamples.kt"
    ))
    .expect("samples");
    let at = src.find(&format!("val {name}: ByteArray = hex(")).expect(name);
    let body = &src[at..at + src[at..].find("\n    )").expect("closed")];
    let hex: String = body.split('"').skip(1).step_by(2).collect();
    (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex")).collect()
}

fn ok(name: &str, b: &[u8]) -> Info {
    match sound_file::read(name, b) {
        Parsed::Ok { value, .. } => value,
        Parsed::Failed(p) => panic!("{name}: {p:?}"),
    }
}

fn refused(name: &str, b: &[u8], part: &str) {
    let p = sound_file::check(name, b);
    assert!(p.len() == 1 && p[0].message.contains(part), "{name}: expected one problem with \"{part}\", got {p:?}");
}

// ---- files made here

fn le(v: u64, n: usize) -> Vec<u8> {
    (0..n).map(|i| (v >> (8 * i)) as u8).collect()
}

// Ogg's CRC bit by bit (not SoundFile's table)
fn ogg_crc(b: &[u8]) -> u32 {
    let mut c = 0u32;
    for &x in b {
        c ^= (x as u32) << 24;
        for _ in 0..8 {
            c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
        }
    }
    c
}

const BOS: u8 = 2;

fn page_of(kind: u8, granule: i64, serial: u32, seq: u32, body: &[u8]) -> Vec<u8> {
    let mut lacing = Vec::new();
    let mut left = body.len();
    while left >= 255 {
        lacing.push(255u8);
        left -= 255;
    }
    lacing.push(left as u8);
    let mut p = b"OggS".to_vec();
    p.extend([0, kind]);
    p.extend(le(granule as u64, 8));
    p.extend(le(serial as u64, 4));
    p.extend(le(seq as u64, 4));
    p.extend([0; 4]);
    p.push(lacing.len() as u8);
    p.extend(lacing);
    p.extend(body);
    let crc = le(ogg_crc(&p) as u64, 4);
    p[22..26].copy_from_slice(&crc);
    p
}

fn page(kind: u8, granule: i64, seq: u32, body: &[u8]) -> Vec<u8> {
    page_of(kind, granule, 1, seq, body)
}

// the fields of a header, low bits first
fn bits(fields: &[(u64, u32)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut n = 0;
    for &(v, width) in fields {
        for i in 0..width {
            if n % 8 == 0 {
                out.push(0u8);
            }
            *out.last_mut().unwrap() |= ((v >> i) as u8 & 1) << (n % 8);
            n += 1;
        }
    }
    out
}

// a setup header of one of each part, and of one mode
fn setup(long: bool) -> Vec<u8> {
    let codebook = [(0, 8), (0x56_4342, 24), (1, 16), (1, 24), (0, 1), (0, 1), (0, 5), (0, 4)];
    let time_and_floor = [(0, 6), (0, 16), (0, 6), (1, 16), (0, 5), (0, 2), (0, 4)];
    let residue_and_mapping =
        [(0, 6), (0, 16), (0, 24), (0, 24), (0, 24), (0, 6), (0, 8), (0, 3), (0, 1), (0, 6), (0, 16), (0, 4), (0, 24)];
    let mode = [(0, 6), (long as u64, 1), (0, 16), (0, 16), (0, 8), (1, 1)];
    [b"\x05vorbis".to_vec(), bits(&[&codebook[..], &time_and_floor, &residue_and_mapping, &mode].concat())].concat()
}

// the three headers' pages; blocks of 64 and 8192 samples
fn headers(rate: u32, channels: u8, version: u32, setup: &[u8]) -> Vec<u8> {
    let mut id = vec![1u8];
    id.extend(b"vorbis");
    id.extend(le(version as u64, 4));
    id.push(channels);
    id.extend(le(rate as u64, 4));
    id.extend([0; 12]);
    id.extend([0xd6, 1]);
    [page(BOS, 0, 0, &id), page(0, 0, 1, b"\x03vorbis"), page(0, 0, 2, setup)].concat()
}

// the headers, then a page of each granule
fn vorbis_of(rate: u32, channels: u8, granules: &[i64], data: &[u8], version: u32) -> Vec<u8> {
    let mut file = headers(rate, channels, version, &setup(false));
    for (i, g) in granules.iter().enumerate() {
        file.extend(page(0, *g, i as u32 + 3, data));
    }
    file
}

// a page of [n] one-byte packets of the first mode, said to end at [granule]
fn blocks(n: usize, granule: i64, seq: u32) -> Vec<u8> {
    let mut p = page(0, granule, seq, &[]);
    p[26] = n as u8;
    p.splice(27.., [vec![1; n], vec![0; n]].concat());
    p[22..26].fill(0);
    let crc = le(ogg_crc(&p) as u64, 4);
    p[22..26].copy_from_slice(&crc);
    p
}

fn vorbis(rate: u32, channels: u8, granules: &[i64]) -> Vec<u8> {
    vorbis_of(rate, channels, granules, &[0; 8], 0)
}

fn chunk(id: &str, body: &[u8]) -> Vec<u8> {
    let mut c = id.as_bytes().to_vec();
    c.extend(le(body.len() as u64, 4));
    c.extend(body);
    c.extend(vec![0; body.len() % 2]);
    c
}

fn riff(chunks: &[u8]) -> Vec<u8> {
    let mut body = b"WAVE".to_vec();
    body.extend(chunks);
    let mut r = b"RIFF".to_vec();
    r.extend(le(body.len() as u64, 4));
    r.extend(body);
    r
}

/// Kotlin's `wav(...)` with its defaults; `align` and `byte_rate` worked out unless set.
struct Wav {
    tag: u64,
    channels: u64,
    rate: u64,
    bits: u64,
    align: Option<u64>,
    byte_rate: Option<u64>,
    data: usize,
    extra: Vec<usize>,
    data_first: bool,
}

impl Default for Wav {
    fn default() -> Wav {
        Wav {
            tag: 1,
            channels: 1,
            rate: 16000,
            bits: 8,
            align: None,
            byte_rate: None,
            data: 160,
            extra: Vec::new(),
            data_first: false,
        }
    }
}

impl Wav {
    fn bytes(&self) -> Vec<u8> {
        let align = self.align.unwrap_or(self.channels * self.bits / 8);
        let byte_rate = self.byte_rate.unwrap_or(self.rate * align);
        let fmt = chunk(
            "fmt ",
            &[
                le(self.tag, 2),
                le(self.channels, 2),
                le(self.rate, 4),
                le(byte_rate, 4),
                le(align, 2),
                le(self.bits, 2),
            ]
            .concat(),
        );
        let others: Vec<u8> = self.extra.iter().flat_map(|n| chunk("LIST", &vec![0; *n])).collect();
        let d = chunk("data", &vec![0; self.data]);
        riff(&if self.data_first { [d, fmt].concat() } else { [fmt, others, d].concat() })
    }
}

fn wav(channels: u64, rate: u64, bits: u64, data: usize) -> Vec<u8> {
    Wav { channels, rate, bits, data, ..Wav::default() }.bytes()
}

const MPEG1: u32 = 0xFFFB9000; // MPEG-1 Layer III, 128 kb/s, 44.1 kHz, stereo: 417 bytes
const MPEG1_MONO: u32 = 0xFFFB90C0;
const MPEG1_48K: u32 = 0xFFFB9400; // 48 kHz: 384 bytes
const MPEG2: u32 = 0xFFF31000; // MPEG-2 Layer III, 8 kb/s, 22.05 kHz: 26 bytes
const MPEG2_SMALL: u32 = 0xFFF31400; // MPEG-2, 8 kb/s, 24 kHz: 24 bytes
const MPEG25: u32 = 0xFFE31000; // MPEG-2.5 Layer III, 8 kb/s, 11.025 kHz: 52 bytes
const LAYER_II: u32 = 0xFFFD9000;
const FREE: u32 = 0xFFFB0000;
const RESERVED: u32 = 0xFFEB9000;

// [n] frames of [header] (its length worked out here), zeros after each header
fn frames(header: u32, n: usize) -> Vec<u8> {
    let length = match header {
        MPEG1 | MPEG1_MONO => 417,
        MPEG1_48K => 384,
        MPEG2 => 26,
        MPEG2_SMALL => 24,
        MPEG25 => 52,
        _ => 64,
    };
    let mut out = vec![0u8; length * n];
    for k in 0..n {
        out[k * length..k * length + 4].copy_from_slice(&header.to_be_bytes());
    }
    out
}

fn id3(size: u8, footer: bool) -> Vec<u8> {
    [
        b"ID3".to_vec(),
        vec![4, 0, if footer { 0x10 } else { 0 }, 0, 0, 0, size],
        vec![0; size as usize],
        vec![0; if footer { 10 } else { 0 }],
    ]
    .concat()
}

fn id3v1() -> Vec<u8> {
    [b"TAG".to_vec(), vec![0; 125]].concat()
}

fn ape(header: bool) -> Vec<u8> {
    let items = [0u8; 20];
    let part = |flags: u64| {
        [b"APETAGEX".to_vec(), le(2000, 4), le(items.len() as u64 + 32, 4), le(1, 4), le(flags, 4), vec![0; 8]].concat()
    };
    let has_header = if header { 0x8000_0000 } else { 0 };
    [if header { part(has_header | 0x2000_0000) } else { Vec::new() }, items.to_vec(), part(has_header)].concat()
}

fn cut(b: &[u8], n: usize) -> Vec<u8> {
    b[..n].to_vec()
}

// ---- Ogg

#[test]
fn real_oggs() {
    assert_eq!(Info { format: Format::Ogg, channels: 2, rate: 8000, ms: 56 }, ok("tap.ogg", &sample("VORBIS")));
    refused("tap.ogg", &sample("OPUS"), "Opus");
}

#[test]
fn synthetic_vorbis() {
    // 4000 samples at 8 kHz: half a second; a packet holding "OggS" is data, the pages walked by their lengths
    let file = vorbis_of(8000, 1, &[-1, 2000, 4000], b"OggS", 0);
    assert_eq!(Info { format: Format::Ogg, channels: 1, rate: 8000, ms: 500 }, ok("a.ogg", &file));
}

#[test]
fn ogg_granules() {
    refused("a.ogg", &vorbis(8000, 1, &[-1, 1 << 40]), "over 1000 ms");
    refused("a.ogg", &vorbis(8000, 1, &[-1, -5]), "bad granule -5");
    // the last granule given, not the largest: 8001 samples at 8 kHz is over a second
    refused("a.ogg", &vorbis(8000, 1, &[-1, 8001]), "over 1000 ms");
    assert_eq!(1000, ok("a.ogg", &vorbis(8000, 1, &[-1, 8000])).ms);
}

// contract: a decoder makes (before + this) / 4 samples of each block after the first, whatever the pages say
#[test]
fn an_ogg_is_as_long_as_its_blocks_whatever_its_granule_says() {
    let long = headers(44100, 2, 0, &setup(true));
    let lying = [long.clone(), blocks(200, 100, 3)].concat();
    refused("a.ogg", &lying, "over 1000 ms long (18391 ms)");
    // what follows the setup's last bit is ignored by a decoder: a list of short modes there says nothing
    let trailed = headers(44100, 2, 0, &[setup(true), setup(false)].concat());
    refused("a.ogg", &[trailed, blocks(200, 100, 3)].concat(), "over 1000 ms long (18391 ms)");
    assert_eq!(145, ok("a.ogg", &[headers(44100, 2, 0, &setup(false)), blocks(200, 6368, 3)].concat()).ms);
    // the last block cut by the granule, as an encoder ends a file: 11 blocks of 4096, the file a second
    assert_eq!(1000, ok("a.ogg", &[long.clone(), blocks(12, 44100, 3)].concat()).ms);
    refused("a.ogg", &[long, blocks(13, 44100, 3)].concat(), "over 1000 ms long (1022 ms)");
}

#[test]
fn an_ogg_a_decoder_would_read_otherwise_is_refused() {
    let head = headers(8000, 1, 0, &setup(false));
    refused("a.ogg", &[head.clone(), page(0, 100, 4, &[0; 8])].concat(), "a page is missing before it");
    refused("a.ogg", &[head.clone(), page(1, 100, 3, &[0; 8])].concat(), "a page is missing before it");
    let short = setup(false);
    refused("a.ogg", &[headers(8000, 1, 0, &short[..40]), page(0, 100, 3, &[0; 8])].concat(), "damaged Vorbis headers");
    refused(
        "a.ogg",
        &[headers(8000, 1, 0, b"\x03vorbis"), page(0, 100, 3, &[0; 8])].concat(),
        "damaged Vorbis headers",
    );
    // block sizes a decoder does not take
    let mut id = head[28..58].to_vec();
    id[28] = 0x68;
    refused(
        "a.ogg",
        &[page(BOS, 0, 0, &id), head[58..].to_vec(), page(0, 100, 3, &[0; 8])].concat(),
        "damaged Vorbis headers",
    );
}

#[test]
fn ogg_ranges() {
    refused("a.ogg", &vorbis(0, 1, &[-1, 100]), "0 Hz");
    refused("a.ogg", &vorbis(96000, 2, &[-1, 100]), "96000 Hz");
    refused("a.ogg", &vorbis(8000, 6, &[-1, 100]), "6 channels");
}

#[test]
fn ogg_streams() {
    let one = vorbis(8000, 1, &[-1, 100]);
    // a second stream: a page of another serial, and a second BOS page of the same
    refused("a.ogg", &[one.clone(), page_of(BOS, 100, 9, 0, &[0; 4])].concat(), "more than one Ogg stream");
    refused("a.ogg", &[one.clone(), page_of(0, 100, 9, 2, &[0; 4])].concat(), "more than one Ogg stream");
    refused("a.ogg", &[one, page_of(BOS, 100, 1, 2, &[0; 4])].concat(), "more than one Ogg stream");
}

#[test]
fn ogg_damage() {
    let real = sample("VORBIS");
    let mut damaged = real.clone();
    let last = damaged.len() - 1;
    damaged[last] = damaged[last].wrapping_add(1);
    refused("a.ogg", &damaged, "CRC");
    refused("a.ogg", &cut(&real, real.len() - 3), "truncated");
    // a page whose segments say more than the file holds
    let one = vorbis(8000, 1, &[-1, 100]);
    refused("a.ogg", &[one.clone(), cut(&one, 30)].concat(), "truncated");
    let mut v1 = one.clone();
    v1[4] = 1;
    refused("a.ogg", &v1, "Ogg version 1");
    // the headers' pages alone (granule 0, or -1 after): no audio, not a 0 ms sound
    refused("a.ogg", &vorbis(8000, 1, &[]), "no audio in the Ogg stream");
    refused("a.ogg", &vorbis(8000, 1, &[-1]), "no audio in the Ogg stream");
    // a first packet of another codec (FLAC's, Speex's), and a Vorbis of a later version
    let flac = [page(BOS, 0, 0, &[b"\x7fFLAC".to_vec(), vec![0; 40]].concat()), page(0, 100, 1, &[0; 8])].concat();
    refused("a.ogg", &flac, "not Ogg Vorbis");
    refused("a.ogg", &vorbis_of(8000, 1, &[-1, 100], &[0; 8], 1), "Vorbis version 1");
}

// ---- WAV

#[test]
fn wav_pcm() {
    assert_eq!(Info { format: Format::Wav, channels: 1, rate: 8000, ms: 100 }, ok("a.wav", &wav(1, 8000, 8, 800)));
    assert_eq!(
        Info { format: Format::Wav, channels: 2, rate: 44100, ms: 50 },
        ok("a.WAV", &wav(2, 44100, 16, 44100 / 20 * 4))
    );
}

#[test]
fn wav_encodings_refused() {
    refused("a.wav", &Wav { tag: 3, bits: 32, ..Wav::default() }.bytes(), "only 8- or 16-bit PCM");
    refused("a.wav", &Wav { tag: 2, bits: 4, ..Wav::default() }.bytes(), "only 8- or 16-bit PCM");
    refused("a.wav", &Wav { tag: 0xFFFE, bits: 16, ..Wav::default() }.bytes(), "only 8- or 16-bit PCM");
    refused("a.wav", &Wav { bits: 24, ..Wav::default() }.bytes(), "only 8- or 16-bit PCM");
}

#[test]
fn wav_header_checked() {
    refused("a.wav", &Wav { align: Some(3), ..Wav::default() }.bytes(), "block align");
    refused("a.wav", &Wav { byte_rate: Some(1), ..Wav::default() }.bytes(), "byte rate");
    let w = Wav { data: 100, ..Wav::default() }.bytes();
    refused("a.wav", &cut(&w, w.len() - 10), "its data runs past");
    refused("a.wav", &Wav { data_first: true, ..Wav::default() }.bytes(), "data before fmt");
    refused("a.wav", &Wav { rate: 4000, ..Wav::default() }.bytes(), "4000 Hz");
    refused("a.wav", &Wav { channels: 3, ..Wav::default() }.bytes(), "3 channels");
    // the RIFF header alone; a fmt and no data; a fmt too short to hold PCM's fields; data of no samples
    refused("a.wav", &cut(&Wav::default().bytes(), 12), "no fmt chunk");
    let empty = Wav { data: 0, ..Wav::default() }.bytes();
    refused("a.wav", &cut(&empty, empty.len() - 8), "no data chunk");
    refused("a.wav", &riff(&[chunk("fmt ", &[0; 14]), chunk("data", &[0; 8])].concat()), "fmt chunk too short");
    refused("a.wav", &empty, "no audio");
}

#[test]
fn wav_chunks() {
    // an odd chunk padded with a byte, then data found where the padding puts it
    assert_eq!(100, ok("a.wav", &Wav { extra: vec![3], data: 1600, ..Wav::default() }.bytes()).ms);
    // 64 chunks walked: fmt, 62 others, data; one more is too many
    assert_eq!(100, ok("a.wav", &Wav { extra: vec![2; 62], data: 1600, ..Wav::default() }.bytes()).ms);
    refused("a.wav", &Wav { extra: vec![2; 63], data: 1600, ..Wav::default() }.bytes(), "over 64 chunks");
}

// ---- MP3

// contract: what lame and ffmpeg write (SoundSamples), an Info frame among them
#[test]
fn real_mp3s() {
    // lame's Info frame counted as a frame: its frame count is never taken
    let xing = ok("a.mp3", &sample("MP3_XING"));
    assert_eq!((Format::Mp3, 2, 44100), (xing.format, xing.channels, xing.rate));
    let plain = ok("a.mp3", &sample("MP3_PLAIN"));
    assert_eq!((1, 22050), (plain.channels, plain.rate));
}

#[test]
fn frames_counted() {
    // 10 MPEG-1 frames at 44.1 kHz: 11520 samples, 262 ms (rounded up)
    assert_eq!(Info { format: Format::Mp3, channels: 2, rate: 44100, ms: 262 }, ok("a.mp3", &frames(MPEG1, 10)));
    assert_eq!(Info { format: Format::Mp3, channels: 1, rate: 44100, ms: 262 }, ok("a.mp3", &frames(MPEG1_MONO, 10)));
    // an ID3v2 skipped, then frames; a footer flag adds ten bytes
    assert_eq!(262, ok("a.mp3", &[id3(20, false), frames(MPEG1, 10)].concat()).ms);
    assert_eq!(262, ok("a.mp3", &[id3(20, true), frames(MPEG1, 10)].concat()).ms);
    // MPEG-2 at 22.05 kHz: 576 samples a frame
    assert_eq!(Info { format: Format::Mp3, channels: 2, rate: 22050, ms: 262 }, ok("a.mp3", &frames(MPEG2, 10)));
    // MPEG-2.5 at 11.025 kHz (the rates shifted twice), 576 samples a frame: 5760 samples, 523 ms
    assert_eq!(Info { format: Format::Mp3, channels: 2, rate: 11025, ms: 523 }, ok("a.mp3", &frames(MPEG25, 10)));
}

#[test]
fn tags_never_trusted() {
    // an Xing and a VBRI frame each saying one frame, 39 frames after: every frame counted, over a second
    let mut xing = frames(MPEG1, 1);
    xing[36..40].copy_from_slice(b"Xing");
    xing[36 + 7] = 1;
    xing[36 + 11] = 1;
    refused("a.mp3", &[xing, frames(MPEG1, 39)].concat(), "over 1000 ms");
    let mut vbri = frames(MPEG1, 1);
    vbri[36..40].copy_from_slice(b"VBRI");
    vbri[36 + 17] = 1;
    refused("a.mp3", &[vbri, frames(MPEG1, 39)].concat(), "over 1000 ms");
}

#[test]
fn frames_refused() {
    refused("a.mp3", &frames(LAYER_II, 2), "not Layer III");
    refused("a.mp3", &frames(FREE, 2), "free-format");
    refused("a.mp3", &frames(RESERVED, 2), "reserved");
    refused("a.mp3", &[frames(MPEG1, 2), frames(MPEG1_48K, 2)].concat(), "change version or sample rate");
    refused("a.mp3", &[frames(MPEG1, 2), frames(MPEG2, 2)].concat(), "change version or sample rate");
    let two = frames(MPEG1, 2);
    refused("a.mp3", &cut(&two, two.len() - 1), "truncated");
    // no search for the first frame after the ID3v2
    refused("a.mp3", &[id3(20, false), vec![0], frames(MPEG1, 2)].concat(), "no MPEG frame");
    // MPEG-2 at 24 kHz, 8 kb/s: 24-byte frames, 4097 of them under 100 KB
    refused("a.mp3", &frames(MPEG2_SMALL, 4097), "over 4096 frames");
    // an ID3v2 cut short (its header, or the size it gives), and one whose size has a byte's top bit set
    refused("a.mp3", &cut(&id3(20, false), 6), "truncated ID3v2");
    refused("a.mp3", &cut(&id3(20, false), 15), "truncated ID3v2");
    let mut top = [id3(20, false), frames(MPEG1, 2)].concat();
    top[6] = 0x80;
    refused("a.mp3", &top, "not sync-safe");
}

#[test]
fn mp3_tail() {
    let f = frames(MPEG1, 2);
    assert_eq!(53, ok("a.mp3", &[f.clone(), id3v1()].concat()).ms);
    assert_eq!(53, ok("a.mp3", &[f.clone(), ape(true)].concat()).ms);
    assert_eq!(53, ok("a.mp3", &[f.clone(), ape(false)].concat()).ms);
    assert_eq!(53, ok("a.mp3", &[f.clone(), ape(true), id3v1()].concat()).ms);
    refused("a.mp3", &[f.clone(), b"garbage!".to_vec()].concat(), "unknown data after its frames");
    refused("a.mp3", &[f, vec![0; 200]].concat(), "unknown data after its frames");
}

// ---- all three

#[test]
fn shared() {
    let w = Wav::default().bytes();
    refused("a.mp3", &w, "its extension and its content differ");
    refused("a.ogg", &frames(MPEG1, 2), "its extension and its content differ");
    refused("a.flac", &w, "not .ogg, .wav or .mp3");
    refused("a.wav", b"hello", "not an Ogg, WAV or MP3");
    refused("a.wav", &vec![0; MAX_BYTES + 1], "over 100 KB");
    assert_eq!(1000, ok("a.wav", &wav(1, 8000, 8, 8000)).ms);
    refused("a.wav", &wav(1, 8000, 8, 8008), "over 1000 ms long (1001 ms)");
}

// every prefix of a real file read without a bug of ours showing ("could not be read": an index past the bytes)
#[test]
fn cut_short_never_crashes() {
    let mut wrong = Vec::new();
    for (name, b) in [
        ("a.ogg", sample("VORBIS")),
        ("a.ogg", sample("OPUS")),
        ("a.mp3", sample("MP3_XING")),
        ("a.mp3", sample("MP3_PLAIN")),
        ("a.wav", Wav::default().bytes()),
    ] {
        for n in 0..b.len() {
            let p = sound_file::check(name, &b[..n]);
            if p.iter().any(|p| p.message.contains("could not be read")) {
                wrong.push(format!("{name} {} cut to {n}: {p:?}", b.len()));
            }
        }
    }
    assert_eq!(Vec::<String>::new(), wrong);
}
