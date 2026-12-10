//! The app's PetFrames (plan, fit, the cells it draws on), PetHost.of and PetPlacer.placeOver as Kotlin answers them
//! (parity/panels/pet-frames, pet-hit, pet-setup, written by tests/kotlin/PetHostGolden.kt).

#[allow(unused)]
mod keys;

use keys::same;
use youmo_board::notice_place::Frame;
use youmo_board::pet_frames::{self, Pixels};
use youmo_board::pet_host::Setup;
use youmo_scene::pet::{Align, Name, Pet, PetState, Place};

fn num<T: std::str::FromStr>(s: &str) -> T {
    s.parse().ok().unwrap()
}

fn st(frames: i32, columns: i32) -> PetState {
    PetState { sheet: String::new(), frames, columns, fps: 8, looped: false }
}

fn pet(place: Place, align: Align, states: Vec<(Name, PetState)>) -> Pet {
    Pet { place, align, size_dp: 40.0, offset_x_dp: 0.0, offset_y_dp: 0.0, states }
}

fn ints(s: &str) -> Vec<i32> {
    s.split(',').map(num).collect()
}

#[test]
fn what_of_a_pet_is_decoded_as_kotlin() {
    same("panels/pet-frames", |f| {
        let (box_px, budget): (i32, i64) = (num(f[0]), num(f[1]));
        let mut states = Vec::new();
        let mut sizes = Vec::new();
        for s in &f[2..] {
            let p: Vec<&str> = s.split(':').collect();
            let name = Name::of(p[0]).unwrap();
            states.push((name, st(num(p[1]), num(p[2]))));
            if let Some((w, h)) = p[3].split_once('x') {
                sizes.push((name, (num(w), num(h))));
            }
        }
        let p = pet(Place::Keyboard, Align::TopEnd, states);
        let size = |n| sizes.iter().find(|(k, _)| *k == n).map(|(_, v)| *v);
        let Some(plan) = pet_frames::plan(&p, size, box_px, budget) else { return vec!["null".into()] };
        let dropped = plan.dropped.iter().map(|n| n.id()).collect::<Vec<_>>().join(",");
        let mut out = vec![plan.still.to_string(), if dropped.is_empty() { "-".into() } else { dropped }];
        for (i, (n, t)) in plan.targets.iter().enumerate() {
            let s = p.state(*n).unwrap();
            let stands = (box_px + i as i32) % 2 == 0;
            let (r, smooth) = pet_frames::fit(t.width / s.columns, t.height / s.rows(), box_px, stands);
            let sample = pet_frames::sample(size(*n).unwrap(), *t);
            out.push(format!(
                "{}:{}x{}:{sample}:{stands}:{},{},{},{}:{smooth}",
                n.id(),
                t.width,
                t.height,
                r.left,
                r.top,
                r.right,
                r.bottom
            ));
        }
        out
    });
}

#[test]
fn the_cells_a_pet_draws_on_as_kotlin() {
    same("panels/pet-hit", |f| {
        let (box_px, cell, stands): (i32, i32, bool) = (num(f[0]), num(f[1]), num(f[2]));
        let sheets: Vec<(Vec<i32>, Vec<u8>)> = f[3..]
            .iter()
            .map(|s| {
                let (d, a) = s.split_once(':').unwrap();
                (ints(d), a.chars().map(|c| c.to_digit(16).unwrap() as u8 * 17).collect())
            })
            .collect();
        let alphas: Vec<Box<dyn Fn(i32, i32) -> u8>> = sheets
            .iter()
            .map(|(d, a)| {
                let w = d[2];
                Box::new(move |x: i32, y: i32| a[(y * w + x) as usize]) as Box<dyn Fn(i32, i32) -> u8>
            })
            .collect();
        let pixels: Vec<Pixels> = sheets
            .iter()
            .zip(&alphas)
            .map(|((d, _), alpha)| Pixels {
                frame_w: d[0],
                frame_h: d[1],
                width: d[2],
                height: d[3],
                alpha: alpha.as_ref(),
            })
            .collect();
        let cells = pet_frames::hit(&pixels, box_px, cell, stands);
        let said: Vec<String> =
            cells.iter().map(|c| format!("{},{},{},{}", c.left, c.top, c.right, c.bottom)).collect();
        vec![if said.is_empty() { "-".into() } else { said.join(" ") }]
    });
}

#[test]
fn which_pet_and_where_over_the_keys_as_kotlin() {
    same("panels/pet-setup", |f| {
        let place = Place::ALL.into_iter().find(|p| p.id() == f[0]).unwrap();
        let align = Align::ALL.into_iter().find(|a| a.id() == f[1]).unwrap();
        let mut p = pet(place, align, vec![(Name::Idle, st(4, 4)), (Name::Drag, st(2, 2))]);
        (p.size_dp, p.offset_x_dp, p.offset_y_dp) = (num(f[2]), num(f[3]), num(f[4]));
        let s = Setup::new(&p, num(f[5]), num(f[6]), num(f[7]), num(f[8]));
        let ltr: bool = num(f[9]);
        let n: Vec<i32> = f[10..].iter().map(|v| num(v)).collect();
        let (keys, tx, bar, (bar_tx, bar_ty, pad_l, pad_r)) = (&n[0..4], n[4], &n[5..9], (n[9], n[10], n[11], n[12]));
        let mut out =
            vec![s.above.to_string(), s.pet.place.id().to_string(), s.pet.state(Name::Drag).is_some().to_string()];
        out.extend(
            [s.size as i64, s.budget, s.cell.into(), s.offset_x.into(), s.offset_y.into(), s.sink_max.into()]
                .into_iter()
                .chain([s.gap.into(), s.bar_size.into(), s.snap.into()])
                .map(|v| v.to_string()),
        );
        let keys = Frame { left: keys[0] + tx, top: keys[1], right: keys[2] + tx, bottom: keys[3] };
        match s.pet.place {
            Place::BarEnd => {
                let room = s.bar_room();
                let (left, right) = if ltr { (bar[0], bar[2] - room) } else { (bar[0] + room, bar[2]) };
                let words = Frame {
                    left: left + bar_tx + pad_l,
                    top: bar[1] + bar_ty,
                    right: right + bar_tx - pad_r,
                    bottom: bar[3] + bar_ty,
                };
                let (l, t) = s.over_keys(&keys, &words, ltr);
                out.extend([room, l, t].map(|v| v.to_string()));
            }
            Place::Keyboard => {
                let (l, t) = s.over_keys(&keys, &keys, ltr);
                out.extend(["-".into(), l.to_string(), t.to_string()]);
            }
            Place::Above => out.extend(["-", "-", "-"].map(String::from)),
        }
        out
    });
}
