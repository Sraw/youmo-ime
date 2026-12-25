//! The skin parts a hostile skin reaches first, as the Kotlin tests that call them directly have them (ProtoWireTest,
//! SkinPartsTest, SkinIconsTest; SkinYaml, SkinJson, RimeCompose and SkinLayoutWriter are compared call by call in
//! skin_corpus.rs), and the sizes a crafted file can make: each held to a time.

use std::rc::Rc;
use std::time::{Duration, Instant};
use youmo_scene::kt::{OBuild, decimal};
use youmo_scene::skin::icons::{self, Pressed};
use youmo_scene::skin::look::{SkinFill, SkinIcon};
use youmo_scene::skin::pixels::{Pixels, PixelsImage, PxBox, SkinImage, argb_of};
use youmo_scene::skin::proto_wire::{self, Message, ProtoWire};
use youmo_scene::skin::rime_compose::{self, RimeCompose};
use youmo_scene::skin::yaml::{self, Y};
use youmo_scene::skin::{Reason, SkinError, baidu_names, json, patch, sound, text};
use youmo_scene::theme::sound_file;

// BaiduFixtures.Proto
#[derive(Default)]
struct Proto(Vec<u8>);

impl Proto {
    fn raw(&mut self, v: i64) {
        let mut v = v as u64;
        loop {
            if v < 0x80 {
                self.0.push(v as u8);
                return;
            }
            self.0.push((v & 0x7F) as u8 | 0x80);
            v >>= 7;
        }
    }
    fn tag(&mut self, n: i32, t: i32) {
        self.raw(((n << 3) | t) as i64);
    }
    fn varint(&mut self, n: i32, v: i64) {
        self.tag(n, proto_wire::VARINT);
        self.raw(v);
    }
    fn fixed64(&mut self, n: i32, v: i64) {
        self.tag(n, proto_wire::FIXED64);
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn fixed32(&mut self, n: i32, v: u32) {
        self.tag(n, proto_wire::FIXED32);
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn bytes(&mut self, n: i32, b: &[u8]) {
        self.tag(n, proto_wire::LENGTH);
        self.raw(b.len() as i64);
        self.0.extend_from_slice(b);
    }
    fn string(&mut self, n: i32, s: &str) {
        self.bytes(n, s.as_bytes());
    }
    fn message(&mut self, n: i32, f: impl FnOnce(&mut Proto)) {
        let inner = proto(f);
        self.bytes(n, &inner);
    }
}

fn proto(f: impl FnOnce(&mut Proto)) -> Vec<u8> {
    let mut p = Proto::default();
    f(&mut p);
    p.0
}

fn broken<T>(r: Result<T, SkinError>) {
    match r {
        Err(e) => assert_eq!(Reason::Broken, e.reason),
        Ok(_) => panic!("read"),
    }
}

fn fields(m: &Message) -> Result<usize, SkinError> {
    m.fields().map(<[_]>::len)
}

#[test]
fn proto_the_four_wire_types_are_read() {
    let b = proto(|p| {
        p.varint(1, 150);
        p.fixed64(2, 0x0102030405060708);
        p.string(3, "键");
        p.fixed32(4, 1.5f32.to_bits());
        p.varint(5, -1);
        p.message(6, |m| m.varint(1, 7));
    });
    let w = ProtoWire::new(&b);
    let m = w.root();
    assert_eq!(Some(150), m.int(1).unwrap());
    assert_eq!(Some(0x0102030405060708), m.long(2).unwrap());
    assert_eq!(Some("键".to_string()), m.string(3).unwrap());
    assert_eq!(Some(1.5), m.float(4).unwrap());
    assert_eq!(Some(-1), m.int(5).unwrap());
    assert_eq!(Some(7), m.message(6).unwrap().unwrap().int(1).unwrap());
    // asked as what it is not: none
    assert_eq!(None, m.string(1).unwrap());
    assert!(m.message(1).unwrap().is_none());
    assert_eq!(None, m.float(1).unwrap());
    assert_eq!(None, m.int(3).unwrap());
}

#[test]
fn proto_a_field_written_twice_is_its_last_and_unknown_ones_are_skipped() {
    let b = proto(|p| {
        p.varint(1, 1);
        p.string(99, "skip");
        p.fixed64(100, 5);
        p.message(101, |m| m.varint(1, 1));
        p.varint(1, 2);
        p.message(2, |m| m.varint(1, 3));
        p.message(2, |m| m.varint(1, 4));
    });
    let w = ProtoWire::new(&b);
    let m = w.root();
    assert_eq!(Some(2), m.int(1).unwrap());
    let twos: Vec<Option<i32>> = m.messages(2).unwrap().iter().map(|x| x.int(1).unwrap()).collect();
    assert_eq!(vec![Some(3), Some(4)], twos);
    assert_eq!(vec![1, 99, 100, 101, 1, 2, 2], m.fields().unwrap().iter().map(|f| f.number).collect::<Vec<_>>());
}

fn nested(levels: i32) -> Vec<u8> {
    let mut inner = proto(|p| p.varint(2, 1));
    for _ in 0..levels - 1 {
        let m = inner;
        inner = proto(|p| p.bytes(1, &m));
    }
    inner
}

fn down<'w, 'a>(m: Rc<Message<'w, 'a>>, levels: i32) -> Result<Rc<Message<'w, 'a>>, SkinError> {
    let mut at = m;
    for _ in 1..levels {
        at = at.message(1)?.expect("a message");
    }
    Ok(at)
}

#[test]
fn proto_messages_nested_past_32_are_broken() {
    let b = nested(proto_wire::MAX_DEPTH);
    let w = ProtoWire::new(&b);
    assert_eq!(Some(1), down(w.root(), proto_wire::MAX_DEPTH).unwrap().int(2).unwrap());
    let b = nested(proto_wire::MAX_DEPTH + 1);
    let w = ProtoWire::new(&b);
    broken(down(w.root(), proto_wire::MAX_DEPTH + 1).and_then(|m| fields(&m)));
}

#[test]
fn proto_a_length_past_its_message_is_broken() {
    // 10 bytes said, 3 there
    broken(fields(&ProtoWire::new(&[0x0A, 10, 1, 2, 3]).root()));
    // within the whole, past the message around it
    let outer = [0x0A, 3, 0x0A, 5, 0];
    let w = ProtoWire::new(&outer);
    broken(w.root().message(1).and_then(|m| fields(&m.expect("a message"))));
}

#[test]
fn proto_a_varint_of_eleven_bytes_is_broken() {
    broken(fields(&ProtoWire::new(&[0x08, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01]).root()));
    // ten: -1, as an int32 is written
    let ten = [0x08, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01];
    assert_eq!(Some(-1), ProtoWire::new(&ten).root().long(1).unwrap());
}

#[test]
fn proto_a_message_cut_short_is_broken() {
    for b in [&[0x08, 0x96][..], &[0x0D, 1, 2], &[0x09, 1, 2, 3, 4, 5, 6, 7], &[0x0A], &[0x80]] {
        broken(fields(&ProtoWire::new(b).root()));
    }
}

#[test]
fn proto_groups_and_unknown_wire_types_are_broken() {
    for t in [3u8, 4, 6, 7] {
        broken(fields(&ProtoWire::new(&[0x08 | t, 0]).root()));
    }
    // field number 0
    broken(fields(&ProtoWire::new(&[0x00, 0]).root()));
}

#[test]
fn proto_nothing_is_a_message_of_no_fields() {
    assert_eq!(0, fields(&ProtoWire::new(&[]).root()).unwrap());
}

#[test]
fn proto_a_big_message_is_looked_up_by_number() {
    let b = proto(|p| {
        p.varint(3, 7);
        p.message(4, |m| (0..1_000).for_each(|_| m.varint(1, 1)));
        (0..100_000).for_each(|_| p.varint(99, 0));
    });
    let w = ProtoWire::new(&b);
    let m = w.root();
    let start = Instant::now();
    // a scan each time: minutes, so a loaded machine is far within this
    for _ in 0..100_000 {
        assert_eq!(Some(7), m.int(3).unwrap());
    }
    assert!(start.elapsed() < Duration::from_secs(20), "{:?}", start.elapsed());
    // a message looked up again is not read again: its fields count once against MAX_FIELDS
    for _ in 0..1_000 {
        assert_eq!(Some(1), m.message(4).unwrap().unwrap().int(1).unwrap());
    }
}

#[test]
fn proto_fields_past_the_limit_are_broken() {
    let most = proto(|p| (0..proto_wire::MAX_FIELDS).for_each(|_| p.varint(1, 0)));
    assert_eq!(proto_wire::MAX_FIELDS as usize, fields(&ProtoWire::new(&most).root()).unwrap());
    let mut more = most.clone();
    more.extend_from_slice(&[8, 0]);
    broken(fields(&ProtoWire::new(&more).root()));
    // nested ones counted too
    let b = proto(|p| p.message(1, |m| (0..proto_wire::MAX_FIELDS).for_each(|_| m.varint(1, 0))));
    let w = ProtoWire::new(&b);
    broken(w.root().message(1).and_then(|m| fields(&m.expect("a message"))));
}

fn legacy(b: &[u8]) -> String {
    format!("gb:{}", b.len())
}

#[test]
fn text_by_its_mark() {
    assert_eq!("名a", text::decode(&[0xFF, 0xFE, 0x0D, 0x54, 0x61, 0], &legacy));
    assert_eq!("名a", text::decode(&[0xFE, 0xFF, 0x54, 0x0D, 0, 0x61], &legacy));
    assert_eq!("名", text::decode(&[&[0xEF, 0xBB, 0xBF][..], "名".as_bytes()].concat(), &legacy));
    assert_eq!("名", text::decode("名".as_bytes(), &legacy));
    // GBK's 名 (0xC3FB) is no UTF-8: the platform's legacy reading
    assert_eq!("gb:2", text::decode(&[0xC3, 0xFB], &legacy));
}

#[test]
fn ini_forgives() {
    let ini = text::ini(
        "a=before any section\n[S]\nk = v \n; c=1\n# c=2\n// c=3\nk=second\nnot a pair\n=empty key\n[]\nlost=1\n[ T ]\nx=1\n[S]\nm=2\n",
    );
    let flat: Vec<(&str, Vec<(&str, &str)>)> =
        ini.iter().map(|(s, kv)| (s.as_str(), kv.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect())).collect();
    assert_eq!(vec![("S", vec![("k", "v"), ("m", "2")]), ("T", vec![("x", "1")])], flat);
    // a crafted file's millions of sections or keys stop at the caps
    let many: String = (0..=text::MAX_SECTIONS + 5).map(|i| format!("[s{i}]\nk=1\n")).collect();
    assert_eq!(text::MAX_SECTIONS, text::ini(&many).len());
    let keys: String = "[s]\n".to_string() + &(0..=text::MAX_KEYS + 5).map(|i| format!("k{i}=1\n")).collect::<String>();
    assert_eq!(text::MAX_KEYS, text::sec(&text::ini(&keys), "s").unwrap().len());
}

#[test]
fn colours_and_numbers() {
    assert_eq!(Some(0xFF112233u32 as i32), text::color(Some("112233")));
    assert_eq!(Some(0x80112233u32 as i32), text::color(Some("0x80112233")));
    assert_eq!(Some(0x80112233u32 as i32), text::color(Some(" #80112233 ")));
    assert_eq!(Some(0xFFABCDEFu32 as i32), text::color(Some("0XabCDef")));
    assert_eq!(None, text::color(Some("12345")));
    assert_eq!(None, text::color(Some("zz1122")));
    assert_eq!(None, text::color(None));
    assert_eq!(Some(vec![1, -2, 3, 4]), text::ints(Some(" 1, -2,3 ,4,9"), 4));
    assert_eq!(None, text::ints(Some("1,2,3"), 4));
    assert_eq!(None, text::ints(Some("1,2,x,4"), 4));
    assert_eq!(None, text::ints(Some("1,2,3,999999999"), 4));
    assert_eq!(None, text::ints(None, 1));
}

// `toIntOrNull` takes any script's decimal digits (`Character.digit`), not only ASCII ones
#[test]
fn numbers_of_full_width_and_other_digits() {
    assert_eq!(Some(1080), text::to_int("１０８０"));
    assert_eq!(Some(-12), text::to_int("-١٢"));
    assert_eq!(Some(7), text::to_int("+७"));
    assert_eq!(Some(vec![0, 0, 1080, 126]), text::ints(Some("０,0,１０８０,126"), 4));
    // a digit past the BMP is two Chars to Kotlin, neither a digit; nor are numbers of other kinds
    assert_eq!(None, text::to_int("𝟏"));
    assert_eq!(None, text::to_int("²"));
    assert_eq!(None, text::to_int("Ⅳ"));
    assert_eq!(None, text::to_int("1-"));
    assert_eq!(None, text::to_int("2147483648"));
    assert_eq!(Some(i32::MIN), text::to_int("-2147483648"));
    assert_eq!((Some(0), Some(9), None), (decimal('０'), decimal('９'), decimal('/')));
}

#[test]
fn pixels() {
    let mut p = Pixels::new(4, 3);
    p.paste(&Pixels::filled(2, 1, 0xFF0000FFu32 as i32), 1, 1);
    assert_eq!(Some(PxBox { left: 1, top: 1, right: 3, bottom: 2 }), p.opaque_bounds());
    assert_eq!(None, Pixels::new(2, 2).opaque_bounds());
    assert!(p.translucent());
    assert_eq!(Some(0xFF0000FFu32 as i32), p.average(false));
    assert_eq!(Some(0x2B0000FF), p.average(true));
    assert_eq!(None, Pixels::new(2, 2).average(true));
    assert_eq!(Some(0xFF0000FFu32 as i32), p.glyph_color());
    assert_eq!(None, Pixels::new(2, 2).glyph_color());
    // a crop held to the image; one wholly out of it none
    let c = p.crop(2, 1, 99, 99).unwrap();
    assert_eq!((2, 2), (c.width, c.height));
    assert!(p.crop(10, 10, 2, 2).is_none());
    assert!(p.crop(0, 0, 0, 5).is_none());
    let whole = p.crop(-5, -5, i32::MAX, i32::MAX).unwrap();
    assert_eq!((p.width, p.height, &p.argb), (whole.width, whole.height, &whole.argb));
    // a flat band stays flat stretched and shrunk; transparent pixels do not darken the edge
    let r = Pixels::filled(3, 3, 0xFF336699u32 as i32).resized(7, 2);
    assert!(r.argb.iter().all(|&x| x == 0xFF336699u32 as i32));
    let half = Pixels::with(2, 1, vec![0xFFFFFFFFu32 as i32, 0]).resized(1, 1);
    assert_eq!(0x80FFFFFFu32 as i32, half.get(0, 0));
    // a nine-patch: corners kept
    let red = 0xFFFF0000u32 as i32;
    let src = Pixels::with(3, 3, (0..9).map(|i| if i == 4 { 0xFF00FF00u32 as i32 } else { red }).collect());
    let one = PxBox { left: 1, top: 1, right: 1, bottom: 1 };
    let n = src.nine(Some(one), 10, 6);
    assert_eq!((red, 0xFF00FF00u32 as i32, red), (n.get(0, 0), n.get(5, 3), n.get(9, 5)));
    let plain = src.nine(None, 10, 6);
    assert_eq!((10, 6), (plain.width, plain.height));
    // insets past the size: cut to half
    assert_eq!(red, src.nine(Some(PxBox { left: 9, top: 9, right: 9, bottom: 9 }), 4, 4).get(0, 0));
    // insets leaving no middle across: none across, no band left undrawn
    assert!(src.nine(Some(PxBox { left: 3, top: 0, right: 0, bottom: 0 }), 8, 3).argb.iter().all(|&x| x != 0));
    // source over: half white over black is grey, transparent over a colour is the colour
    let mut d = Pixels::filled(2, 1, 0xFF000000u32 as i32);
    d.over(&Pixels::with(2, 1, vec![0x80FFFFFFu32 as i32, 0]), 0, 0);
    assert_eq!((0xFF808080u32 as i32, 0xFF000000u32 as i32), (d.get(0, 0), d.get(1, 0)));
    d.over(&Pixels::filled(5, 5, 0xFF0000FFu32 as i32), 1, -2);
    assert_eq!(0xFF0000FFu32 as i32, d.get(1, 0));
    let mut t = Pixels::new(2, 1);
    t.over(&Pixels::with(1, 1, vec![0x80FFFFFFu32 as i32]), 0, 0);
    assert_eq!(0x80FFFFFFu32 as i32, t.get(0, 0));
    // a paste partly out of the image
    let mut q = Pixels::new(3, 3);
    q.paste(&Pixels::filled(3, 3, -1), -2, 2);
    assert_eq!((-1, 0), (q.get(0, 2), q.get(1, 2)));
    q.paste(&Pixels::filled(1, 1, -1), 5, 0);
    let img = PixelsImage(q);
    assert_eq!(2, img.pixels(1, 1, 2, 2).width);
    assert_eq!(1, img.pixels(9, 9, 2, 2).width);
}

// SkinFixtures.wav: [ms] of 16-bit PCM at [rate], [channels]
fn wav(ms: i32, rate: i32, channels: i32) -> Vec<u8> {
    let n = (rate * ms / 1000 * channels) as usize;
    let mut out = vec![0u8; 44 + 2 * n];
    let le = |out: &mut Vec<u8>, at: usize, v: i32, k: usize| (0..k).for_each(|i| out[at + i] = (v >> (8 * i)) as u8);
    out[0..4].copy_from_slice(b"RIFF");
    le(&mut out, 4, 36 + 2 * n as i32, 4);
    out[8..16].copy_from_slice(b"WAVEfmt ");
    le(&mut out, 16, 16, 4);
    le(&mut out, 20, 1, 2);
    le(&mut out, 22, channels, 2);
    le(&mut out, 24, rate, 4);
    le(&mut out, 28, rate * channels * 2, 4);
    le(&mut out, 32, channels * 2, 2);
    le(&mut out, 34, 16, 2);
    out[36..40].copy_from_slice(b"data");
    le(&mut out, 40, 2 * n as i32, 4);
    for i in 0..n {
        le(&mut out, 44 + 2 * i, ((i % 64) as i32 - 32) * 500, 2);
    }
    out
}

// SoundSamples.kt's [name], as tests/sound_file.rs reads it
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

#[test]
fn sounds_as_a_theme_takes_them() {
    let short = wav(50, 44100, 1);
    let (name, bytes) = sound::convert("res/Click Me!.WAV", &short).unwrap();
    assert_eq!("clickme.wav", name);
    assert!(sound_file::check(&name, &bytes).is_empty());
    // stereo 48 kHz for 3 s: a second, mono, at most 100 KB
    let long = sound::convert("x.wav", &wav(3000, 48000, 2)).unwrap().1;
    assert!(long.len() <= sound_file::MAX_BYTES);
    assert!(sound_file::check("x.wav", &long).is_empty());
    // cut at MAX_MS, not shorter: its frames are its rate's for that long
    let le = |at: usize, n: usize| (0..n).map(|i| (long[at + i] as i64) << (8 * i)).sum::<i64>();
    assert_eq!(le(24, 4) * sound_file::MAX_MS / 1000, (long.len() as i64 - 44) / le(32, 2));
    assert!(sound::convert("x.flac", &short).is_none());
    assert!(sound::convert("x.wav", &[0; 100]).is_none());
    assert_eq!(Some("sound.ogg".to_string()), sound::convert("....ogg", &sample("VORBIS")).map(|s| s.0));
    assert_eq!(Some("b.mp3".to_string()), sound::convert("A/B.mp3", &sample("MP3_PLAIN")).map(|s| s.0));
    assert!(sound::convert("x.ogg", &[0; 200]).is_none());
}

// `isLetterOrDigit` within a Char: numbers that are no decimal digit (②, Ⅳ, ²) are left out, a full-width digit kept
#[test]
fn a_sound_is_named_by_its_letters_and_digits() {
    let short = wav(50, 44100, 1);
    assert_eq!("a１b.wav", sound::convert("a①Ⅳ²１b.wav", &short).unwrap().0);
    assert_eq!("键盘_1-x.wav", sound::convert("键盘_1-x 𠀀.wav", &short).unwrap().0);
}

#[test]
fn same_fills_by_pixels_and_insets() {
    let px = Rc::new(Pixels::filled(4, 4, -1));
    let copy = Rc::new(Pixels::filled(4, 4, -1));
    let one = PxBox { left: 1, top: 1, right: 1, bottom: 1 };
    let img = |p: &Rc<Pixels>, b: Option<PxBox>| SkinFill::image(p.clone(), b);
    let a = img(&px, Some(one));
    let rows = [
        ("same pixels (a copy), same insets", Some(img(&px, Some(one))), Some(img(&copy, Some(one))), true),
        (
            "same pixels, other insets",
            Some(img(&px, Some(one))),
            Some(img(&copy, Some(PxBox { left: 2, ..one }))),
            false,
        ),
        ("same pixels, insets and none", Some(img(&px, Some(one))), Some(img(&px, None)), false),
        ("other pixels", Some(img(&px, None)), Some(img(&Rc::new(Pixels::filled(4, 4, 0)), None)), false),
        ("two of none", None, None, true),
    ];
    for (why, x, y, same) in &rows {
        assert_eq!(*same, patch::same(x.as_ref(), y.as_ref()), "{why}");
    }
    assert!(patch::same(Some(&a), Some(&a)), "one instance");
}

// SkinPartsTest.aiff: an AIFF of a click, [frames] of mono PCM at [rate]
fn aiff(form: &str, comp: &str, bits: i32, frames: i32, rate: i32) -> Vec<u8> {
    let data: Vec<u8> = (0..frames * bits / 8).map(|i| (i % 50) as u8).collect();
    let comm = if form == "AIFC" { 22 } else { 18 };
    let mut out = Vec::new();
    let be = |out: &mut Vec<u8>, v: i32, n: i32| (0..n).rev().for_each(|i| out.push((v >> (8 * i)) as u8));
    out.extend_from_slice(b"FORM");
    be(&mut out, 4 + 8 + comm + 8 + 8 + data.len() as i32, 4);
    out.extend_from_slice(form.as_bytes());
    out.extend_from_slice(b"COMM");
    be(&mut out, comm, 4);
    be(&mut out, 1, 2);
    be(&mut out, frames, 4);
    be(&mut out, bits, 2);
    // the rate as an 80-bit extended float
    let mut e = 16383 + 63;
    let mut m = rate as i64;
    while m > 0 && m & (1i64 << 63) == 0 {
        m <<= 1;
        e -= 1;
    }
    be(&mut out, e, 2);
    be(&mut out, (m as u64 >> 32) as i32, 4);
    be(&mut out, m as i32, 4);
    if form == "AIFC" {
        out.extend_from_slice(comp.as_bytes());
    }
    out.extend_from_slice(b"SSND");
    be(&mut out, 8 + data.len() as i32, 4);
    be(&mut out, 0, 4);
    be(&mut out, 0, 4);
    out.extend_from_slice(&data);
    out
}

#[test]
fn aiff_becomes_wav() {
    for (form, comp, bits) in [("AIFF", "NONE", 16), ("AIFC", "sowt", 16), ("AIFF", "NONE", 8)] {
        let a = aiff(form, comp, bits, 2205, 22050);
        let w = sound::aiff_to_wav(&a).unwrap_or_else(|| panic!("{form} {comp} {bits}"));
        assert_eq!(b"RIFF", &w[..4]);
        assert!(sound::convert("tock.aiff", &a).is_some());
    }
    // compressed AIFC, 24-bit, a rate of nothing, a chunk longer than the file
    assert!(sound::aiff_to_wav(&aiff("AIFC", "ima4", 16, 100, 22050)).is_none());
    assert!(sound::aiff_to_wav(&aiff("AIFF", "NONE", 24, 100, 22050)).is_none());
    assert!(sound::aiff_to_wav(&aiff("AIFF", "NONE", 16, 100, 1)).is_none());
    let cut = aiff("AIFF", "NONE", 16, 100, 22050);
    assert!(sound::aiff_to_wav(&cut[..cut.len() - 10]).is_none());
    assert!(sound::aiff_to_wav(b"FORMxxxxWAVE").is_none());
}

// xorshift: the same bytes every run
struct Rnd(u64);

impl Rnd {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below.max(1) as u64) as usize
    }
}

const FUZZ: usize = 400;

#[test]
fn sounds_fuzzed() {
    let mut rnd = Rnd(7);
    let seeds = [wav(40, 44100, 1), aiff("AIFF", "NONE", 16, 900, 22050), aiff("AIFC", "sowt", 8, 900, 22050)];
    for i in 0..FUZZ {
        let mut b = seeds[i % seeds.len()].clone();
        for _ in 0..1 + rnd.next(6) {
            let at = rnd.next(b.len().min(80));
            b[at] = rnd.next(256) as u8;
        }
        let cut = b[..rnd.next(b.len() + 1)].to_vec();
        // never panics; what it gives a theme takes
        for x in [&b, &cut] {
            for name in ["a.wav", "a.aiff"] {
                if let Some((n, out)) = sound::convert(name, x) {
                    assert!(sound_file::check(&n, &out).is_empty());
                }
            }
        }
    }
}

#[test]
fn text_fuzzed() {
    let mut rnd = Rnd(11);
    for _ in 0..FUZZ {
        let b: Vec<u8> = (0..rnd.next(300)).map(|_| rnd.next(256) as u8).collect();
        let s = text::decode(&b, &legacy);
        text::ini(&s);
        text::ints(Some(&s), 4);
        text::color(Some(&s));
    }
}

const WHITE: i32 = 0xFFFFFFFFu32 as i32;
const GREY: i32 = 0xFF808080u32 as i32;

fn face(w: i32, h: i32, margin: i32, color: i32) -> Pixels {
    let mut p = Pixels::new(w, h);
    p.paste(&Pixels::filled(w - 2 * margin, h - 2 * margin, color), margin, margin);
    p
}

fn gradient(w: i32, h: i32, from: i32, to: i32) -> Pixels {
    let argb = (0..w * h)
        .map(|i| {
            let t = (i / w) as f64 / h as f64;
            let ch = |s: i32| (((from >> s) & 0xFF) as f64 * (1.0 - t) + ((to >> s) & 0xFF) as f64 * t) as i32;
            argb_of(0xFF, ch(16), ch(8), ch(0))
        })
        .collect();
    Pixels::with(w, h, argb)
}

// 100 opaque pixels, [off] of them far from the rest
fn mostly(off: i32) -> Pixels {
    Pixels::with(10, 10, (0..100).map(|i| if i < off { 0xFF000000u32 as i32 } else { WHITE }).collect())
}

#[test]
fn one_colour_is_ninety_five_percent_of_its_opaque_pixels() {
    assert_eq!(Some(WHITE), icons::mono(&mostly(0)));
    assert_eq!(Some(argb_of(0xFF, 242, 242, 242)), icons::mono(&mostly(5)));
    assert_eq!(None, icons::mono(&mostly(6)));
    // transparent and half-transparent pixels are not counted
    assert_eq!(Some(GREY), icons::mono(&face(20, 20, 4, GREY)));
    assert_eq!(None, icons::mono(&Pixels::new(4, 4)));
    assert_eq!(None, icons::mono(&gradient(20, 20, WHITE, 0xFF000000u32 as i32)));
}

#[test]
fn a_pressed_icon_is_the_same_a_colour_or_its_own() {
    let icon = |pressed: Option<Pixels>| SkinIcon { normal: face(40, 40, 8, WHITE), pressed };
    assert!(matches!(icons::pressed(&icon(None)), Pressed::Same));
    assert!(matches!(icons::pressed(&icon(Some(face(40, 40, 8, WHITE)))), Pressed::Same));
    assert!(matches!(icons::pressed(&icon(Some(face(40, 40, 8, GREY)))), Pressed::Color(c) if c == GREY));
    // another shape, or not of one colour
    assert!(matches!(icons::pressed(&icon(Some(face(40, 40, 4, GREY)))), Pressed::Image));
    assert!(matches!(icons::pressed(&icon(Some(gradient(40, 40, WHITE, GREY)))), Pressed::Image));
}

#[test]
fn fit_shrinks_the_longer_side_only() {
    let small = face(100, 50, 0, WHITE);
    assert_eq!(small.argb, icons::fit(&small, icons::ICON_SIDE).argb);
    let big = icons::fit(&face(512, 256, 0, WHITE), icons::ICON_SIDE);
    assert_eq!((256, 128), (big.width, big.height));
    let tall = icons::fit(&face(100, 400, 0, WHITE), 200);
    assert_eq!((50, 200), (tall.width, tall.height));
}

#[test]
fn icon_names_and_keys() {
    for (name, icon) in [
        ("toolbarMenuItem_Face", Some("emoji")),
        ("toolbarMenuItem_KEYBOARD", Some("choose-keyboard")),
        ("toolbarMenuItem_Edit", Some("cursor-move")),
        ("toolbarMenuItem_Clipboard", Some("clipboard")),
        ("toolbarMenuItem_Settings", Some("input-method-settings")),
        ("toolbarMenuItem_Skin", Some("theme")),
        ("toolbarMenuItem_Float", Some("floating")),
        ("toolbarMenuItem_Game", None),
    ] {
        assert_eq!(icon, icons::by_toolbar_name(name), "{name}");
    }
    assert_eq!(Some("enter"), icons::by_baidu_code("F39"));
    assert_eq!(Some("key.enter"), icons::key_of("search"));
    assert_eq!(Some("key[role=shift]"), icons::key_of("shift-locked"));
    assert_eq!(None, icons::key_of("emoji"));
    // every name a key or the bar is styled by is one the app has
    assert!(icons::BY_BAIDU_CODE.iter().all(|(_, i)| icons::is_name(i)));
    assert!(icons::TOOLBAR_WORDS.iter().all(|(_, i)| icons::is_name(i)));
    let keyed =
        ["backspace", "shift", "shift-once", "shift-locked", "language"].into_iter().chain(youmo_scene::icons::RETURN);
    assert!(keyed.into_iter().all(|k| icons::key_of(k).is_some() && icons::is_name(k)));
}

// Regex("KEY_(.+?)…").matchEntire: the action at least one character
#[test]
fn a_baidu_key_has_an_action() {
    assert!(baidu_names::key("KEY_").is_none());
    assert!(baidu_names::key("KEY_\n").is_none());
    let k = baidu_names::key("KEY_A_S2_x").unwrap();
    assert_eq!(("a", Some(2), Some("x")), (k.action.as_str(), k.state, k.variant.as_deref()));
    assert_eq!("_S2", baidu_names::key("KEY__S2").unwrap().action);
}

#[test]
fn an_ordered_map_built_keeps_its_first_place_and_last_value() {
    let mut m = OBuild::new();
    m.put("b".to_string(), 1);
    m.put("a".to_string(), 2);
    m.put("b".to_string(), 3);
    assert!(!m.put_new("a".to_string(), 9));
    assert!(m.put_new("c".to_string(), 4));
    assert_eq!(Some(&3), m.get("b"));
    assert_eq!(vec![("b".to_string(), 3), ("a".to_string(), 2), ("c".to_string(), 4)], m.done());
    // over a map with a key twice, as `oget` finds it: the first
    let twice = OBuild::from(vec![("k".to_string(), 1), ("k".to_string(), 2)]);
    assert_eq!(Some(&1), twice.get("k"));
}

// a crafted text of 10⁵ keys: Kotlin's LinkedHashMap reads it in linear time, and so must these (a scan per key took
// some 10¹⁰ steps)
const KEYS: usize = 100_000;
const BUDGET: Duration = Duration::from_secs(10);

fn timed<T>(what: &str, f: impl FnOnce() -> T) -> T {
    let t0 = Instant::now();
    let out = f();
    assert!(t0.elapsed() < BUDGET, "{what}: {:?}", t0.elapsed());
    out
}

#[test]
fn a_text_of_many_keys_is_read_in_time() {
    let block: String = (0..KEYS).map(|i| format!("k{i:06}: v\n")).collect();
    let y = timed("block", || yaml::parse(&block));
    assert_eq!(KEYS, yaml::map(&y).unwrap().len());
    let flow = format!("{{{}}}", (0..KEYS).map(|i| format!("k{i}: v")).collect::<Vec<_>>().join(", "));
    assert_eq!(KEYS, yaml::map(&timed("flow", || yaml::parse(&flow))).unwrap().len());
    // a big anchor merged into a map, and merged again
    let merged = format!("a: &a {flow}\nb:\n  <<: *a\n  <<: *a\n  own: 1\n");
    let m = timed("merge", || yaml::parse(&merged));
    assert_eq!(KEYS + 1, yaml::map(yaml::get(&m, "b").unwrap()).unwrap().len());
    let j = format!("{{{}}}", (0..KEYS).map(|i| format!("\"k{i}\": 1")).collect::<Vec<_>>().join(","));
    let parsed = timed("json", || json::parse(&j)).unwrap();
    assert_eq!(KEYS, parsed.obj().unwrap().len());
    // a key once more: its first place, its last value
    let again = timed("again", || yaml::parse(&format!("{block}k000000: w\n")));
    assert_eq!(Some("w"), yaml::string(yaml::get(&again, "k000000").unwrap()));
}

// as many as MAX_NODES lets a theme put together
const THEME_KEYS: usize = 40_000;

#[test]
fn a_theme_of_many_keys_is_put_together_in_time() {
    let keys: String = (0..THEME_KEYS).map(|i| format!("  k{i}: v\n")).collect();
    // a map over an included one, its keys merged one by one; then patched over
    let base = format!("style:\n{keys}");
    let main = format!("__include: base:/\nstyle:\n{keys}patch:\n  style/k0: w\n");
    let mut files = |id: &str| Ok(if id == "base" { yaml::parse(&base) } else { None });
    let c = timed("compose", || RimeCompose::new(&mut files).compose(yaml::parse(&main), "main")).unwrap();
    assert_eq!(THEME_KEYS, yaml::map(yaml::get(&c.root, "style").unwrap()).unwrap().len());
}

// the open question of the review: includes chained MAX_CHAIN deep, each a map 64 deep, put together and dropped on
// a thread of Android's 1 MB stack (an overflow is no panic: nothing catches it)
#[test]
fn deep_includes_fit_a_small_stack() {
    let deep = |leaf: &str| {
        format!("{}{leaf}\n", (0..yaml::MAX_DEPTH - 2).map(|d| format!("{}d:\n", " ".repeat(d))).collect::<String>())
    };
    let texts: Vec<String> = (0..rime_compose::MAX_CHAIN)
        .map(|i| {
            let pad = " ".repeat(yaml::MAX_DEPTH - 2);
            let inc =
                if i + 1 < rime_compose::MAX_CHAIN { format!("{pad}__include: f{}:/\n", i + 1) } else { String::new() };
            format!("{}{inc}", deep(&format!("{pad}k{i}: v")))
        })
        .collect();
    let done = std::thread::Builder::new()
        // unoptimized frames are some four times larger: the 1 MB (twice what it takes) holds in `cargo test --release`
        .stack_size(if cfg!(debug_assertions) { 8 << 20 } else { 1 << 20 })
        .spawn(move || {
            let trees: Vec<Y> = texts.iter().map(|t| yaml::parse(t)).collect();
            let mut files = |id: &str| {
                Ok(id
                    .strip_prefix('f')
                    .and_then(|n| n.parse::<usize>().ok())
                    .and_then(|n| trees.get(n).cloned())
                    .flatten())
            };
            let main = yaml::parse("__include: f0:/\n");
            let c = RimeCompose::new(&mut files).compose(main, "main");
            c.map(|c| yaml::map(&c.root).is_some())
        })
        .unwrap()
        .join()
        .expect("no overflow");
    assert!(done.unwrap());
}

// a skin's thin strip stretched wide: its half-way image across first would be gigabytes, an abort no import catches
#[test]
fn a_thin_strip_is_resized_down_first() {
    let (red, green, blue) = (0xFFFF0000u32 as i32, 0xFF00FF00u32 as i32, 0xFF0000FFu32 as i32);
    // its left column red above and green below, its right blue: an axis swapped or flipped moves a corner's colour
    let (w, h) = (2, 200_000);
    let strip = Pixels::with(
        w,
        h,
        (0..w * h)
            .map(|i| {
                if i % w == 1 {
                    blue
                } else if i / w < h / 2 {
                    red
                } else {
                    green
                }
            })
            .collect(),
    );
    // 100 × 200,000 across first: past the limit
    let r = strip.resized(100, 10);
    assert_eq!((r.width, r.height), (100, 10));
    assert_eq!((r.get(0, 0), r.get(0, 9), r.get(99, 0), r.get(99, 9)), (red, green, blue, blue));
}

#[test]
#[should_panic(expected = "resized to")]
fn a_resize_past_the_limit_is_refused() {
    Pixels::filled(1, 1, 0xFF336699u32 as i32).resized(100_000, 100_000);
}

// Kotlin's SkinPartsTest and SkinFormatsTest hold the same
#[test]
fn a_tall_strip_stretched_wide_goes_down_first() {
    let (dark, light) = (0xFF102030u32 as i32, 0xFFF0E0D0u32 as i32);
    let strip = Pixels::with(1, 20_000, (0..20_000).map(|i| if i < 10_000 { dark } else { light }).collect());
    let wide = strip.resized(4096, 4);
    assert_eq!([dark, dark, light, light], [0, 1, 2, 3].map(|y| wide.argb[y * 4096 + 4095]));
}

#[test]
fn a_mapping_merged_over_and_over_is_read_quickly() {
    let n = 40_000;
    let keys: String = (0..n).map(|i| format!("  k{i}: 1\n")).collect();
    let text = format!("a: &a\n{keys}b:\n{}c: 1\n", "  <<: *a\n".repeat(n));
    let at = Instant::now();
    yaml::parse(&text).unwrap();
    assert!(at.elapsed() < Duration::from_secs(10), "{:?}", at.elapsed());
}
