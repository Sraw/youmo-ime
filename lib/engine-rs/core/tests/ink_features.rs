// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! contract: the recognizer's input held to `parity/handwriting/ink-golden.json.gz`, made by the training sources'
//! `gen_golden.py` through `portable.py`: what the models were trained on, so a feature drawn otherwise misreads.

use serde_json::Value;
use youmo_engine::handwriting::features::{
    CHAR_PATH_DIM, DIRS, RASTER, SIZE, char_image, char_path, rasterize, resample, thin,
};

fn cases() -> Vec<Value> {
    let gz = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/handwriting/ink-golden.json.gz")).unwrap();
    // a gzip member with no optional fields: its 10-byte header, deflate, an 8-byte trailer
    assert_eq!((gz[0], gz[1], gz[3]), (0x1f, 0x8b, 0), "a plain gzip member");
    let json = miniz_oxide::inflate::decompress_to_vec(&gz[10..gz.len() - 8]).unwrap();
    let golden: Value = serde_json::from_slice(&json).unwrap();
    let chars = golden["chars"].as_array().unwrap().clone();
    assert!(!chars.is_empty());
    chars
}

fn strokes(case: &Value) -> Vec<Vec<f32>> {
    let stroke = |s: &Value| s.as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
    case["strokes"].as_array().unwrap().iter().map(stroke).collect()
}

fn floats(case: &Value, key: &str) -> Vec<f32> {
    case[key].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect()
}

fn bits(case: &Value, key: &str) -> Vec<bool> {
    case[key].as_str().unwrap().chars().map(|c| c == '1').collect()
}

fn assert_close(expected: &[f32], actual: &[f32], tolerance: f32) {
    assert_eq!(expected.len(), actual.len());
    let worst = expected.iter().zip(actual).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
    assert!(worst <= tolerance, "worst difference {worst}");
}

#[test]
fn the_raster_and_its_skeleton_are_the_training_codes_pixel_for_pixel() {
    for case in cases() {
        let raster = rasterize(&strokes(&case), RASTER).unwrap();
        assert_eq!(raster, bits(&case, "raster"));
        assert_eq!(thin(&raster, RASTER, RASTER), bits(&case, "skeleton"));
    }
}

#[test]
fn the_characters_image_planes_are_the_training_codes() {
    for case in cases() {
        let planes = char_image(&strokes(&case)).unwrap();
        assert_eq!(planes.len(), (1 + DIRS) * SIZE * SIZE);
        assert_close(&floats(&case, "planes"), &planes, 1e-4);
    }
}

#[test]
fn the_characters_path_is_the_training_codes() {
    for case in cases() {
        assert_close(&floats(&case, "path"), &char_path(&strokes(&case)).unwrap(), 1e-5);
    }
}

#[test]
fn a_lone_point_is_a_dot_and_a_path_of_one_point_has_no_move() {
    let dot = vec![vec![10f32, 10.0]];
    assert!((15..=25).contains(&rasterize(&dot, RASTER).unwrap().iter().filter(|&&b| b).count()));
    let path = char_path(&dot).unwrap();
    assert_eq!(path.len(), CHAR_PATH_DIM);
    assert_eq!(path, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn resampling_keeps_both_ends_and_steps_evenly_between_them() {
    let q = resample(&[0.0, 0.0, 10.0, 0.0], 3.0);
    assert_close(&[0.0, 0.0, 3.0, 0.0, 6.0, 0.0, 9.0, 0.0, 10.0, 0.0], &q, 1e-6);
    // a stroke that never moves is its one point
    assert_eq!(resample(&[5.0, 5.0, 5.0, 5.0], 1.0), [5.0, 5.0]);
}

#[test]
fn no_ink_or_a_stroke_that_is_not_pairs_is_refused() {
    assert!(char_path(&[]).is_err());
    assert!(char_image(&[vec![]]).is_err());
    assert!(char_path(&[vec![1.0, 2.0, 3.0]]).is_err());
}
