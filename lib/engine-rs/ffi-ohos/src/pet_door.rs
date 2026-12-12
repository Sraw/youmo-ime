//! N-API for `pet`: the theme's pet, its frames, place and touches.
use crate::ohos::SceneTheme;
use crate::pet::{
    self, PetBox, PetDecode, PetDraw, PetMoved, PetSaid, PetSheet, PetSize, PetSpot, PetStand, PetUp, Petted,
};
use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::Uint8Array;

#[napi]
pub struct ScenePet(Petted);

/// The theme's pet, none where it has none: [petAbove] 宠物可以站到键盘上面, the bar's height in vp, the system's touch
/// slop px, long press and double tap ms.
#[napi(catch_unwind)]
#[allow(clippy::too_many_arguments)]
pub fn pet_of(
    theme: &SceneTheme,
    pet_above: bool,
    bar_dp: f64,
    density: f64,
    low_memory: bool,
    slop: f64,
    long_ms: f64,
    double_ms: f64,
) -> Option<ScenePet> {
    Petted::of(&theme.0, pet_above, bar_dp, density, low_memory, slop, long_ms as i64, double_ms as i64).map(ScenePet)
}

/// What a key's send plays, none: "typing", "delete", "enter", "space" (for tests and the log).
#[napi(catch_unwind)]
pub fn pet_trigger(send: String) -> Option<String> {
    pet::trigger_of(&send).map(|t| format!("{t:?}").to_lowercase())
}

#[napi(catch_unwind)]
pub fn pet_spot_in(spots: String, landscape: bool, floating: bool) -> Option<PetSpot> {
    pet::spot_in(&spots, landscape, floating)
}

#[napi(catch_unwind)]
pub fn pet_spot_set(spots: String, landscape: bool, floating: bool, to: Option<PetSpot>) -> String {
    pet::spot_set(&spots, landscape, floating, to)
}

#[napi(catch_unwind)]
pub fn pet_said(spot: PetSpot) -> PetSaid {
    pet::said(&spot)
}

#[napi]
impl ScenePet {
    #[napi(catch_unwind)]
    pub fn size(&self) -> i32 {
        self.0.size()
    }

    #[napi(catch_unwind)]
    pub fn above(&self) -> bool {
        self.0.above()
    }

    #[napi(catch_unwind)]
    pub fn bar_room(&self) -> i32 {
        self.0.bar_room()
    }

    #[napi(catch_unwind)]
    pub fn room_needed(&self) -> i32 {
        self.0.room_needed()
    }

    #[napi(catch_unwind)]
    pub fn drawn(&self, bx: f64, by: f64) -> bool {
        self.0.drawn(bx, by)
    }

    #[napi(catch_unwind)]
    pub fn sheets(&self) -> Vec<PetSheet> {
        self.0.sheets()
    }

    #[napi(catch_unwind)]
    pub fn plan(&mut self, sizes: Vec<PetSize>) -> Vec<PetDecode> {
        self.0.plan(&sizes)
    }

    #[napi(catch_unwind)]
    pub fn loaded(&mut self, decoded: Vec<String>) -> bool {
        self.0.loaded(&decoded)
    }

    /// Each decoded sheet's pixels, as `readPixelsToBuffer` gives them, `rows[i]` bytes a row.
    #[napi(catch_unwind)]
    pub fn hit(
        &mut self,
        names: Vec<String>,
        widths: Vec<i32>,
        heights: Vec<i32>,
        rows: Vec<i32>,
        pixels: Vec<Uint8Array>,
    ) {
        let n = names.len();
        if [widths.len(), heights.len(), rows.len(), pixels.len()].iter().any(|&l| l != n) {
            // the sheets past the shortest list are left out: the pet drawn, its touches passing through them
            crate::ohos::hilog(youmo_typist::typist::Level::Error, "a pet's sheets", "lists of unlike lengths");
        }
        let sheets: Vec<(String, i32, i32, i32, &[u8])> = names
            .into_iter()
            .zip(widths)
            .zip(heights)
            .zip(rows)
            .zip(pixels.iter())
            .map(|((((n, w), h), r), p)| (n, w, h, r, &p[..]))
            .collect();
        self.0.hit(&sheets);
    }

    #[napi(catch_unwind)]
    pub fn show(&mut self, on: bool, now: f64) {
        self.0.show(on, now as i64);
    }

    /// A key sent [send]: true where a waiting tap runs now.
    #[napi(catch_unwind)]
    pub fn key(&mut self, send: String, now: f64) -> bool {
        self.0.key(&send, now as i64)
    }

    /// A finger went `down` or `up` on the keys or the bar, or all were taken off them (`cancel`): true where a waiting
    /// tap runs now.
    #[napi(catch_unwind)]
    pub fn keys_touched(&mut self, edge: String, now: f64) -> bool {
        self.0.keys_touched(&edge, now as i64)
    }

    #[napi(catch_unwind)]
    pub fn frame(&mut self, now: f64) -> Option<PetDraw> {
        self.0.frame(now as i64)
    }

    #[napi(catch_unwind)]
    pub fn next_at(&mut self, now: f64) -> f64 {
        self.0.next_at(now as i64) as f64
    }

    /// Not standing above: its box's left and top.
    #[napi(catch_unwind)]
    pub fn over_keys(&self, keys: PetBox, words: PetBox, ltr: bool) -> Vec<i32> {
        let (l, t) = self.0.over_keys(&keys, &words, ltr);
        vec![l, t]
    }

    #[napi(catch_unwind)]
    pub fn stand(
        &mut self,
        keys: PetBox,
        top: i32,
        ltr: bool,
        saved: Option<PetSpot>,
        bar: PetBox,
        slot: i32,
    ) -> PetStand {
        self.0.stand(&keys, top, ltr, saved.as_ref(), &bar, slot)
    }

    #[napi(catch_unwind)]
    pub fn box_above(&self) -> Option<PetBox> {
        self.0.box_above()
    }

    #[napi(catch_unwind)]
    pub fn faded(&self, x: f64, top: f64, bottom: f64) -> bool {
        self.0.faded(x, top, bottom)
    }

    #[napi(catch_unwind)]
    pub fn takes(&self, faded: bool, writes: bool, actions: String) -> bool {
        self.0.takes(faded, writes, &actions)
    }

    #[napi(catch_unwind)]
    pub fn lifted(&self) -> bool {
        self.0.lifted()
    }

    #[napi(catch_unwind)]
    pub fn down(&mut self, now: f64, x: f64, y: f64, bx: f64, by: f64, takes: bool) -> String {
        self.0.down(now as i64, x, y, bx, by, takes).into()
    }

    #[napi(catch_unwind)]
    pub fn held(&mut self, now: f64) -> bool {
        self.0.held(now as i64)
    }

    #[napi(catch_unwind)]
    pub fn moved(&mut self, x: f64, y: f64) -> Option<PetMoved> {
        self.0.moved(x, y)
    }

    #[napi(catch_unwind)]
    pub fn up(&mut self, now: f64, x: f64, y: f64, double: bool) -> PetUp {
        self.0.up(now as i64, x, y, double)
    }

    #[napi(catch_unwind)]
    pub fn timeout(&mut self, now: f64) -> String {
        self.0.timeout(now as i64).into()
    }

    #[napi(catch_unwind)]
    pub fn cancel(&mut self, now: f64) -> bool {
        self.0.cancel(now as i64)
    }

    #[napi(catch_unwind)]
    pub fn perform(&mut self, gesture: String, actions: String, password: bool, now: f64) -> Option<String> {
        self.0.perform(&gesture, &actions, password, now as i64)
    }

    #[napi(catch_unwind)]
    pub fn double_set(&self, actions: String) -> bool {
        Petted::double_set(&actions)
    }

    #[napi(catch_unwind)]
    pub fn running(&mut self, on: bool) {
        self.0.running(on);
    }

    #[napi(catch_unwind)]
    pub fn spot_now(&self, saved: Option<PetSpot>) -> Option<PetSpot> {
        self.0.spot_now(saved.as_ref())
    }

    #[napi(catch_unwind)]
    pub fn nudged(&self, from: PetSpot, step: String) -> Option<PetSpot> {
        self.0.nudged(&from, &step)
    }
}
