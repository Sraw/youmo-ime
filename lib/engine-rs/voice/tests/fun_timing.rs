// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The enhanced voice's timing rules, as ime-core's FunCalibrationTest, FunIntervalTest, FunReleaseTest, FunHeatTest
//! and FunCoresTest hold them.

use youmo_voice::fun::config::FunConfig;
use youmo_voice::fun::timing::*;

fn close(a: f64, b: f64, eps: f64) {
    assert!((a - b).abs() <= eps, "{a} vs {b}");
}

fn cal(stored: CalibrationState) -> FunCalibration {
    FunCalibration::new(stored, FunConfig::default().slowed)
}

fn state(a: f64, b: f64, c: f64, n: i32) -> CalibrationState {
    CalibrationState { tick_ms0: a, tick_ms_per_s: b, whole_ms_per_s: c, samples: n }
}

const GUESS: CalibrationState = CalibrationState::GUESS;

#[test]
fn nothing_known_the_guess_then_the_guess_line_scaled_to_one_tick() {
    let mut c = cal(CalibrationState::NONE);
    assert_eq!(GUESS, c.now);
    assert!(!c.tick(2.0, 100, false, 0));
    close(100.0, c.now.tick_ms(2.0), 0.01);
    close(GUESS.tick_ms_per_s / GUESS.tick_ms0, c.now.tick_ms_per_s / c.now.tick_ms0, 1e-9);
    close(GUESS.whole_ms_per_s * c.now.tick_ms(5.0) / GUESS.tick_ms(5.0), c.now.whole_ms_per_s, 1e-9);
}

#[test]
fn an_eight_second_parts_tick_within_a_second_streams() {
    assert_eq!(None, CalibrationState::NONE.streams());
    assert_eq!(Some(true), state(200.0, 100.0, 0.0, 1).streams());
    assert_eq!(Some(false), state(200.0, 101.0, 0.0, 1).streams());
}

#[test]
fn ticks_spread_over_parts_fit_a_line_whole_blocks_a_cost_a_second() {
    let mut c = cal(CalibrationState::NONE);
    for (s, ms) in [(1.0, 55), (2.0, 90), (4.0, 157), (6.0, 218), (8.0, 289)] {
        c.tick(s, ms, false, 0);
    }
    close(33.09, c.now.tick_ms_per_s, 0.01);
    close(22.8, c.now.tick_ms0, 0.1);
    c.whole(10.0, 250, false);
    close(25.0, c.now.whole_ms_per_s, 1e-9);
    let after = c.after();
    assert_eq!(1, after.samples);
    close(c.now.tick_ms_per_s, after.tick_ms_per_s, 1e-9);
}

#[test]
fn a_line_that_would_start_below_zero_goes_through_it() {
    let mut c = cal(CalibrationState::NONE);
    for (s, ms) in [(2.0, 10), (4.0, 60), (6.0, 110)] {
        c.tick(s, ms, false, 0);
    }
    assert_eq!(0.0, c.now.tick_ms0);
    close(920.0 / 56.0, c.now.tick_ms_per_s, 1e-9);
}

#[test]
fn what_was_kept_moves_part_of_the_way_to_this_talk() {
    let stored = state(10.0, 30.0, 30.0, 4);
    let mut c = cal(stored);
    assert_eq!(stored, c.now);
    c.whole(10.0, 400, false);
    assert_eq!(state(10.0, 30.0, 33.0, 5), c.after());
}

#[test]
fn hot_samples_are_not_learnt() {
    let stored = state(10.0, 30.0, 30.0, 4);
    let mut c = cal(stored);
    c.tick(4.0, 500, true, 0);
    c.whole(4.0, 500, true);
    assert_eq!(stored, c.after());
}

#[test]
fn slower_than_kept_by_half_again_is_not_learnt_and_twice_in_a_row_is_heat() {
    let stored = state(0.0, 10.0, 10.0, 2);
    let mut c = cal(stored);
    assert!(!c.tick(2.0, 131, false, 0));
    assert!(!c.tick(2.0, 20, false, 0));
    assert!(!c.whole(2.0, 131, false));
    assert!(c.tick(2.0, 131, false, 0));
    assert_eq!(state(0.0, 10.0, 10.0, 3), c.after());
    let mut none = cal(CalibrationState::NONE);
    none.tick(2.0, 10_000, false, 0);
    assert!(!none.tick(2.0, 10_000, false, 0));
}

#[test]
fn a_tick_told_it_may_take_longer_is_not_learnt_within_that_nor_breaks_a_slow_streak() {
    let stored = state(0.0, 10.0, 10.0, 2);
    let mut c = cal(stored);
    assert!(!c.tick(2.0, 131, false, 0));
    assert!(!c.tick(2.0, 700, false, 800));
    assert!(c.whole(2.0, 131, false));
    assert_eq!(stored, c.after());
    assert!(c.tick(2.0, 900, false, 800));
    assert!(!c.tick(2.0, 25, false, 800));
    assert_eq!(stored, c.after());
}

#[test]
fn a_target_no_wider_than_the_line_gave_the_clocks_no_room() {
    let stored = state(0.0, 100.0, 100.0, 2);
    let mut a = cal(stored);
    a.tick(2.0, 190, false, 200);
    assert_ne!(stored, a.after());
    let mut b = cal(stored);
    b.tick(2.0, 190, false, 400);
    assert_eq!(stored, b.after());
}

#[test]
fn a_short_part_is_not_heat_against_a_line_through_the_origin() {
    let mut c = cal(state(0.0, 20.0, 50.0, 3));
    assert!(!c.tick(0.4, 60, false, 0));
    assert!(!c.tick(0.3, 55, false, 0));
    assert!(!c.tick(4.0, 300, false, 0));
}

#[test]
fn interval_2_s_at_least_longer_within_the_duty_back_as_part_ends_age_out() {
    let mut interval = FunInterval::new(&FunConfig::default());
    assert_eq!(2000, interval.ms(0, 300.0));
    assert_eq!(3002, interval.ms(0, 1351.0));
    interval.part_end(0, 3000);
    close(0.1, interval.share(1000), 1e-9);
    assert_eq!(3002, interval.ms(1000, 1051.0));
    assert_eq!(2333, interval.ms(31_000, 1050.0));
    assert_eq!(0.0, interval.share(31_000));
}

#[test]
fn a_tick_target_is_its_share_less_the_part_ends_never_under_the_tick() {
    let mut interval = FunInterval::new(&FunConfig::default());
    assert_eq!(800, interval.tick_target_ms(0, 2000, 300.0));
    interval.part_end(0, 3000);
    assert_eq!(900, interval.tick_target_ms(1000, 3000, 500.0));
    assert!(900.0 / 3000.0 + interval.share(1000) <= FunConfig::default().duty);
    assert_eq!(1051, interval.tick_target_ms(1000, 3002, 1051.0));
    assert_eq!(800, interval.tick_target_ms(31_000, 2000, 300.0));
}

#[test]
fn part_ends_past_the_duty_leave_ticks_far_apart() {
    let mut interval = FunInterval::new(&FunConfig::default());
    interval.part_end(0, 15_000);
    close(10_000.0, interval.ms(0, 100.0) as f64, 1.0);
}

fn plan(costs: &[f64], last: bool) -> Vec<bool> {
    release_plan(costs, last, 2000)
}

#[test]
fn the_blocks_the_release_plan_recognizes_whole_within_the_budget() {
    assert_eq!(vec![false, false, true], plan(&[1376.0, 1376.0, 1376.0], true));
    assert_eq!(vec![true, true, false], plan(&[500.0, 600.0, 2500.0], true));
    assert_eq!(vec![true, false, true], plan(&[300.0, 1900.0, 1000.0], true));
    assert_eq!(vec![false, true], plan(&[1500.0, 1500.0], false));
    assert_eq!(Vec::<bool>::new(), plan(&[], true));
}

#[test]
fn seams_from_the_newest_back_never_putting_out_a_block_chosen() {
    assert_eq!(vec![false, true], release_seams(&[500.0, 600.0], &[Some(600.0), Some(1500.0)], &[true, true], 2000));
    assert_eq!(vec![true, false], release_seams(&[500.0, 600.0], &[Some(600.0), Some(1600.0)], &[true, true], 2000));
    assert_eq!(vec![false, false], release_seams(&[1500.0, 600.0], &[Some(1600.0), None], &[false, true], 2000));
}

#[test]
fn heat_moderate_a_forecast_or_power_saving_unknown_headroom_says_nothing() {
    assert_eq!(Tier::Stream, heat_tier(1, None, false));
    assert_eq!(Tier::PartByPart, heat_tier(MODERATE, None, false));
    assert_eq!(Tier::Stream, heat_tier(0, Some(f32::NAN), false));
    assert_eq!(Tier::Stream, heat_tier(0, Some(0.9), false));
    assert_eq!(Tier::PartByPart, heat_tier(0, Some(1.0), false));
    assert_eq!(Tier::PartByPart, heat_tier(0, Some(0.2), true));
}

#[test]
fn the_fastest_allowed_cores_ties_to_the_higher_number() {
    let freqs = [1_800_000, 1_800_000, 1_800_000, 1_800_000, 2_400_000, 2_400_000, 2_400_000, 3_000_000];
    assert_eq!(0xE0, pick_cores(&freqs, 0xFF, 3));
    assert_eq!(0x70, pick_cores(&freqs, 0x7F, 3));
    assert_eq!(0x0C, pick_cores(&freqs, 0x0F, 2));
    assert_eq!(0, pick_cores(&freqs, 0, 3));
    assert_eq!(0, pick_cores(&[0; 8], 0xFF, 3));
    assert_eq!(0, pick_cores(&[], -1, 3));
    // an offline core read as 0 between: the big ones past it still picked, every core allowed
    assert_eq!(0b1100, pick_cores(&[1_800_000, 0, 3_000_000, 3_000_000], -1, 2));
}
