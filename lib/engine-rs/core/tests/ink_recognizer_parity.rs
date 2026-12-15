// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A written character as Kotlin's `InkRecognizer` reads it from made-up scores of its two models
//! (`parity/handwriting/recognizer*`, written by ime-eval's InkRecognizerParityTest), with what each model was run on.
//! Numbers are their bits.

use youmo_engine::handwriting::InkReading;
use youmo_engine::handwriting::recognizer::{InkNets, InkRecognizer, RecognizerError};

#[derive(Default)]
struct Nets {
    runs: Vec<String>,
    image: Vec<f32>,
    path: Vec<f32>,
}

impl Nets {
    fn ran(&mut self, name: &str, shape: &[i64], x: &[f32]) {
        let shape: Vec<String> = shape.iter().map(i64::to_string).collect();
        self.runs.push(format!("{name} {} {}", shape.join(","), x.len()));
    }
}

impl InkNets for &mut Nets {
    fn image(&mut self, x: &[f32], shape: [i64; 4], _classes: usize) -> Result<Vec<f32>, String> {
        self.ran("image", &shape, x);
        Ok(self.image.clone())
    }
    fn path(&mut self, x: &[f32], shape: [i64; 3], _classes: usize) -> Result<Vec<f32>, String> {
        self.ran("path", &shape, x);
        Ok(self.path.clone())
    }
}

fn floats(s: &str) -> Vec<f32> {
    s.split(',').filter(|v| !v.is_empty()).map(|v| f32::from_bits(u32::from_str_radix(v, 16).unwrap())).collect()
}

fn strokes(s: &str) -> Vec<Vec<f32>> {
    let stroke = |s: &str| if s == "_" { vec![] } else { s.split(',').map(|v| v.parse().unwrap()).collect() };
    if s.is_empty() { vec![] } else { s.split(';').map(stroke).collect() }
}

fn shown(r: &InkReading) -> String {
    let bits = |v: f64| if v.is_nan() { "nan".into() } else { format!("{:x}", v.to_bits()) };
    let of = |(t, &s): (&Vec<u16>, &f64)| format!("{}/{}", String::from_utf16(t).unwrap(), bits(s));
    r.texts.iter().zip(&r.scores).map(of).collect::<Vec<_>>().join(" ")
}

#[test]
fn characters_as_kotlin() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/handwriting");
    let input = std::fs::read_to_string(format!("{dir}/recognizer-in.txt")).unwrap();
    let expected = std::fs::read_to_string(format!("{dir}/recognizer.tsv")).unwrap();
    assert_eq!(input.lines().count(), expected.lines().count());
    for (i, (line, expected)) in input.lines().zip(expected.lines()).enumerate() {
        let f: Vec<&str> = line.split('\t').collect();
        let mut nets = Nets { runs: vec![], image: floats(f[5]), path: floats(f[6]) };
        let chars = f[3].to_string() + &f[2].replace('r', "\r").replace('n', "\n");
        let read = InkRecognizer::new(&mut nets, &chars, floats(f[4]))
            .and_then(|mut r| r.character(&strokes(f[1]), f[0].parse().unwrap()));
        let read = read.map_or_else(|e| format!("! {e}"), |r| shown(&r));
        assert_eq!(format!("{}\t{read}", nets.runs.join("; ")), expected, "recognizer.tsv line {}", i + 1);
    }
}

/// Knows how many scores are asked for, and fails one of its models.
struct Failing(&'static str);

impl Failing {
    fn run(&self, name: &str, classes: usize) -> Result<Vec<f32>, String> {
        if self.0 == name { Err(format!("{name} of {classes}")) } else { Ok(vec![0.0; classes]) }
    }
}

impl InkNets for Failing {
    fn image(&mut self, _x: &[f32], _shape: [i64; 4], classes: usize) -> Result<Vec<f32>, String> {
        self.run("image", classes)
    }
    fn path(&mut self, _x: &[f32], _shape: [i64; 3], classes: usize) -> Result<Vec<f32>, String> {
        self.run("path", classes)
    }
}

#[test]
fn a_model_that_fails_fails_that_character_alone_and_says_why() {
    let read = |fails| InkRecognizer::new(Failing(fails), "天地人", vec![0.0; 3]).unwrap().character(&[[1.0, 2.0]], 2);
    for fails in ["image", "path"] {
        let error = read(fails).unwrap_err();
        assert_eq!(error, RecognizerError::Net(format!("{fails} of 3")));
        assert_eq!(error.to_string(), format!("{fails} of 3"));
    }
    assert_eq!(read("").unwrap().texts.concat(), "天地".encode_utf16().collect::<Vec<_>>());
}

/// Scores a class above the rest, and keeps how many classes it was asked for.
struct Favouring(usize, Vec<usize>);

impl Favouring {
    fn run(&mut self, classes: usize) -> Result<Vec<f32>, String> {
        self.1.push(classes);
        Ok((0..classes).map(|i| if i == self.0 { 5.0 } else { 0.0 }).collect())
    }
}

impl InkNets for &mut Favouring {
    fn image(&mut self, _x: &[f32], _shape: [i64; 4], classes: usize) -> Result<Vec<f32>, String> {
        self.run(classes)
    }
    fn path(&mut self, _x: &[f32], _shape: [i64; 3], classes: usize) -> Result<Vec<f32>, String> {
        self.run(classes)
    }
}

#[test]
fn a_class_beyond_the_basic_plane_is_one_class_and_reads_as_its_two_units() {
    // 𬌗 of the 通用规范汉字表 is two UTF-16 units: a class each code point, not each unit
    let mut nets = Favouring(1, vec![]);
    let reading = InkRecognizer::new(&mut nets, "天𬌗人\n", vec![0.0; 3]).unwrap().character(&[[1.0, 2.0]], 3).unwrap();
    assert_eq!(nets.1, [3, 3]);
    assert_eq!(reading.texts[0], "𬌗".encode_utf16().collect::<Vec<_>>());
    assert_eq!(reading.texts[0].len(), 2);
    assert_eq!(String::from_utf16(&reading.texts[0]).unwrap(), "𬌗");
    assert_eq!(reading.texts[1..].concat(), "天人".encode_utf16().collect::<Vec<_>>());
}
