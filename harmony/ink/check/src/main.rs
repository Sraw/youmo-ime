// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `ink-check <libyoumo_ink.so> <text pack> <inks> <golden>`: the runtime dlopened and the models mapped from the pack
//! as the keyboard does, every ink of inks.py read, and the readings held to Android's (golden.tsv, by
//! InkGoldenTest): the same first character always, and the score of each of Android's 20 within [`TOLERANCE`]. Also
//! that what is not a model, or not all there, is refused with a reason. Exits 1 if anything is off.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::time::Instant;
use youmo_engine::handwriting::features;
use youmo_pack::DataSource;

/// KleidiAI, which Android's library has and this one not, moves scores up to 0.017: more than this is another cause.
const TOLERANCE: f64 = 0.05;

type Open = unsafe extern "C" fn(c_int, u64, u64, *mut c_char, usize) -> *mut c_void;
type Run =
    unsafe extern "C" fn(*mut c_void, *const f32, *const i64, usize, *mut f32, usize, *mut c_char, usize) -> c_int;
type Close = unsafe extern "C" fn(*mut c_void);

unsafe extern "C" {
    fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
}
const RTLD_NOW: c_int = 2;

struct Ink {
    open: Open,
    run: Run,
    close: Close,
}

struct Model<'a>(&'a Ink, *mut c_void);

impl Drop for Model<'_> {
    fn drop(&mut self) {
        unsafe { (self.0.close)(self.1) }
    }
}

fn said(why: &[c_char]) -> String {
    unsafe { CStr::from_ptr(why.as_ptr()) }.to_string_lossy().into_owned()
}

impl Ink {
    fn load(path: &str) -> Result<Ink, String> {
        let path = CString::new(path).unwrap();
        unsafe {
            let lib = dlopen(path.as_ptr(), RTLD_NOW);
            if lib.is_null() {
                return Err(CStr::from_ptr(dlerror()).to_string_lossy().into_owned());
            }
            let symbol = |name: &CStr| match dlsym(lib, name.as_ptr()) {
                p if p.is_null() => Err(format!("no {name:?}")),
                p => Ok(p),
            };
            Ok(Ink {
                open: std::mem::transmute::<*mut c_void, Open>(symbol(c"youmo_ink_open")?),
                run: std::mem::transmute::<*mut c_void, Run>(symbol(c"youmo_ink_run")?),
                close: std::mem::transmute::<*mut c_void, Close>(symbol(c"youmo_ink_close")?),
            })
        }
    }

    fn open(&self, file: &File, offset: u64, length: u64) -> Result<Model<'_>, String> {
        let mut why = [0; 256];
        let m = unsafe { (self.open)(file.as_raw_fd(), offset, length, why.as_mut_ptr(), why.len()) };
        if m.is_null() { Err(said(&why)) } else { Ok(Model(self, m)) }
    }
}

impl Model<'_> {
    fn run(&self, x: &[f32], shape: &[i64], count: usize) -> Result<Vec<f32>, String> {
        assert_eq!(shape.iter().product::<i64>(), x.len() as i64);
        let (mut out, mut why) = (vec![0f32; count], [0; 256]);
        let (w, n) = (why.as_mut_ptr(), why.len());
        match unsafe { (self.0.run)(self.1, x.as_ptr(), shape.as_ptr(), shape.len(), out.as_mut_ptr(), count, w, n) } {
            0 => Ok(out),
            _ => Err(said(&why)),
        }
    }
}

/// `InkRecognizer.logSoftmax`.
fn log_softmax(v: &mut [f32]) {
    let max = v.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let log = max as f64 + v.iter().map(|&x| ((x - max) as f64).exp()).sum::<f64>().ln();
    for x in v {
        *x = (*x as f64 - log) as f32;
    }
}

/// The process's `Pss` and `Private_Dirty`, MB.
fn memory() -> String {
    let all = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
    let mb = |key: &str| {
        let kb = all
            .lines()
            .find_map(|l| l.strip_prefix(key))
            .and_then(|l| l.split_whitespace().next()?.parse::<f64>().ok());
        kb.map_or("?".to_string(), |k| format!("{:.1}", k / 1024.0))
    };
    format!("PSS {} MB, private dirty {} MB", mb("Pss:"), mb("Private_Dirty:"))
}

fn check(lib: &str, pack: &str, inks: &str, golden: &str) -> Result<bool, String> {
    let text = |e: std::io::Error| e.to_string();
    println!("start: {}", memory());
    let ink = Ink::load(lib)?;
    let source = DataSource::open(Path::new(pack)).map_err(text)?;
    let bytes = |name: &str| -> Result<Vec<u8>, String> {
        let (f, r) = source.open_region(name).map_err(text)?;
        let mut b = vec![0; r.length as usize];
        std::os::unix::fs::FileExt::read_exact_at(&f, &mut b, r.offset).map_err(text)?;
        Ok(b)
    };
    let chars = String::from_utf8(bytes("handwriting/chars.txt")?).map_err(|e| e.to_string())?;
    let chars: Vec<char> = chars.trim_end_matches(['\r', '\n']).chars().collect();
    let prior: Vec<f32> =
        bytes("handwriting/prior.data")?.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
    assert_eq!(prior.len(), chars.len(), "a frequency for each character");
    let began = Instant::now();
    let open = |name: &str| {
        let (f, r) = source.open_region(name).map_err(text)?;
        println!("{name}: {} bytes at {} (mod 64: {})", r.length, r.offset, r.offset % 64);
        ink.open(&f, r.offset, r.length).map_err(|e| format!("{name}: {e}"))
    };
    let (image, path) = (open("handwriting/char_image.ort")?, open("handwriting/char_path.ort")?);
    println!("both open in {:.1} ms: {}", began.elapsed().as_secs_f64() * 1000.0, memory());

    let inks = std::fs::read_to_string(inks).map_err(text)?;
    let golden = std::fs::read_to_string(golden).map_err(text)?;
    let golden: Vec<&str> = golden.lines().filter(|l| !l.starts_with('#')).collect();
    assert_eq!(inks.lines().count(), golden.len(), "a reading of Android's for each ink");
    let (mut right, mut first, mut order, mut worst, mut ms) = (0, 0, 0, 0f64, [0f64; 2]);
    for (line, expected) in inks.lines().zip(&golden) {
        let (name, strokes) = line.split_once('\t').ok_or("an ink without a tab")?;
        let strokes: Vec<Vec<f32>> =
            strokes.split(';').map(|s| s.split(',').map(|v| v.parse().unwrap()).collect()).collect();
        let x = features::char_image(&strokes).map_err(|e| format!("{name}: {e:?}"))?;
        let p = features::char_path(&strokes).map_err(|e| format!("{name}: {e:?}"))?;
        let t = Instant::now();
        let side = features::SIZE as i64;
        let mut a = image.run(&x, &[1, 1 + features::DIRS as i64, side, side], chars.len())?;
        ms[0] += t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        let dim = features::CHAR_PATH_DIM;
        let mut b = path.run(&p, &[1, (p.len() / dim) as i64, dim as i64], chars.len())?;
        ms[1] += t.elapsed().as_secs_f64() * 1000.0;
        log_softmax(&mut a);
        log_softmax(&mut b);
        // InkRecognizer's weights
        let s: Vec<f64> =
            (0..chars.len()).map(|i| 0.7 * a[i] as f64 + (1.0 - 0.7) * b[i] as f64 + 0.2 * prior[i] as f64).collect();
        let mut best: Vec<usize> = (0..chars.len()).collect();
        best.sort_by(|&i, &j| s[j].total_cmp(&s[i]));

        let android: Vec<(char, f64)> = expected
            .split(' ')
            .map(|r| (r.chars().next().unwrap(), r[r.chars().next().unwrap().len_utf8()..].parse().unwrap()))
            .collect();
        assert_eq!(android.len(), 20, "{name}: Android's 20");
        right += (name.starts_with(chars[best[0]])) as usize;
        let same = chars[best[0]] == android[0].0;
        first += same as usize;
        order += android.iter().zip(&best).all(|(r, &i)| r.0 == chars[i]) as usize;
        let off = android.iter().map(|&(c, score)| {
            let i = chars.iter().position(|&x| x == c).expect("a character of the model's");
            (s[i] - score).abs()
        });
        // not f64::max, which drops a NaN
        let off = off.fold(0f64, |m, d| if d <= m { m } else { d });
        if !same || !(off <= TOLERANCE) {
            println!("OFF {name}: {} here, {} on Android, scores {off:.4} apart", chars[best[0]], android[0].0);
        }
        worst = if off <= worst { worst } else { off };
    }
    let n = golden.len();
    println!("after {n} inks: {}", memory());
    println!("a run: image {:.1} ms, path {:.1} ms", ms[0] / n as f64, ms[1] / n as f64);
    println!(
        "first as Android's {first}/{n}, all 20 in its order {order}/{n}, scores at most {worst:.4} apart; first is the character {right}/{n}"
    );
    let mut good = first == n && worst <= TOLERANCE;

    let (file, region) = source.open_region("handwriting/char_path.ort").map_err(text)?;
    let size = file.metadata().map_err(text)?.len();
    let not_a_file = File::open("/dev/null").map_err(text)?;
    let refused = [
        ("past the file's end", ink.open(&file, size - 4096, 8192).err()),
        ("an offset past it", ink.open(&file, u64::MAX, 1).err()),
        ("empty", ink.open(&file, region.offset, 0).err()),
        ("no file", ink.open(&not_a_file, 0, 1).err()),
        ("the model less its end", ink.open(&file, region.offset, region.length - 4096).err()),
        ("the model less its start", ink.open(&file, region.offset + 4096, region.length - 4096).err()),
        ("other bytes of the pack", ink.open(&file, 0, 1 << 20).err()),
        ("an input of another shape", path.run(&[0.0; 8], &[1, 1, 8], chars.len()).err()),
        ("an empty input", path.run(&[], &[1, 0, 7], chars.len()).err()),
        ("too few scores asked for", path.run(&[0.0; 14], &[1, 2, 7], 5).err()),
    ];
    for (what, why) in refused {
        good &= why.as_ref().is_some_and(|w| !w.is_empty());
        println!("{what}: {}", why.map_or("NOT REFUSED".to_string(), |w| w.replace('\n', " ")));
    }
    Ok(good)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [lib, pack, inks, golden] = &args[..] else {
        eprintln!("ink-check <libyoumo_ink.so> <text pack> <inks> <golden>");
        std::process::exit(2);
    };
    match check(lib, pack, inks, golden) {
        Ok(true) => println!("PASS"),
        Ok(false) => {
            println!("FAIL");
            std::process::exit(1)
        }
        Err(e) => {
            println!("FAIL: {e}");
            std::process::exit(1)
        }
    }
}
