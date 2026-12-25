//! The floating keyboard's moves for HarmonyOS, as Android's `FloatingPlacer` and `FloatingHandle` take them from board:
//! a drag that docks it when let go at the bottom (`FloatingDrag`), the docked strip's grip held to float it
//! (`GripPress`, `under_finger`), the shrink from the docked keyboard (`start_scale`, `pivot`); and what the theme says of
//! its frame and strip (scene's `WindowLooks`).
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use youmo_board::floating;
#[cfg(target_env = "ohos")]
use youmo_board::floating::Spot;
use youmo_board::floating_drag::FloatingDrag;
#[cfg(target_env = "ohos")]
use youmo_board::floating_drag::GripPress;
use youmo_scene::engine::window_looks::{Frame, Handle, WindowLooks, dark_buttons_on};
use youmo_scene::theme::cascade::Cascades;
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::pack_check::over;
use youmo_scene::theme::selector::Set;
use youmo_scene::wire::{self, ThemeText};

object! {
    /// Where a drag puts it: its spot (a share of the room each way), its place in px in the room, whether it is in the
    /// docking zone and which way a resize would grow.
    pub struct DragStep {
        pub x: f64,
        pub y: f64,
        pub left: f64,
        pub top: f64,
        pub in_zone: bool,
        pub grows_down: bool,
    }
}

/// One drag's step: the keyboard [w] by [h] at [left], [top] in a room [room_w] by [room_h] (px from its corner), the
/// finger moved down [dy] since the last.
#[allow(clippy::too_many_arguments)]
pub fn drag_step(
    drag: &mut FloatingDrag,
    left: f32,
    top: f32,
    dy: f32,
    size: (f32, f32),
    room: (f32, f32),
    handle_bottom: bool,
) -> DragStep {
    let top = drag.moved(top, dy, (room.1 - size.1).max(0.0));
    let spot = floating::spot(left, top, size, room);
    let (left, top) = floating::place(spot, size, room);
    let grows = floating::grows_down(handle_bottom, top, top + size.1, 0.0, room.1);
    let [x, y, left, top] = [spot.x, spot.y, left, top].map(f64::from);
    DragStep { x, y, left, top, in_zone: drag.in_zone(), grows_down: grows }
}

/// Dragging by the strip (Android's RustFloatingDrag): [slop] px pushed on down from the lowest place enters the zone.
#[cfg(target_env = "ohos")]
#[napi]
pub struct FloatingDragDoor(FloatingDrag);

#[cfg(target_env = "ohos")]
#[napi]
impl FloatingDragDoor {
    #[napi(constructor, catch_unwind)]
    pub fn new(slop: f64) -> Self {
        FloatingDragDoor(FloatingDrag::new(slop as f32))
    }

    /// A drag begins; [slack] px of the finger below where the keyboard can go is taken up first.
    #[napi(catch_unwind)]
    pub fn start(&mut self, slack: f64) {
        self.0.start(slack as f32);
    }

    #[napi(catch_unwind)]
    #[allow(clippy::too_many_arguments)]
    pub fn moved(
        &mut self,
        left: f64,
        top: f64,
        dy: f64,
        w: f64,
        h: f64,
        room_w: f64,
        room_h: f64,
        handle_bottom: bool,
    ) -> DragStep {
        let size = (w as f32, h as f32);
        drag_step(&mut self.0, left as f32, top as f32, dy as f32, size, (room_w as f32, room_h as f32), handle_bottom)
    }

    #[napi(catch_unwind)]
    pub fn in_zone(&self) -> bool {
        self.0.in_zone()
    }
}

/// The docked strip's grip held for the long-press time floats the keyboard (Android's RustGripPress).
#[cfg(target_env = "ohos")]
#[napi]
pub struct GripPressDoor(GripPress);

#[cfg(target_env = "ohos")]
#[napi]
impl GripPressDoor {
    #[napi(constructor, catch_unwind)]
    pub fn new(slop: f64, grip_width: f64) -> Self {
        GripPressDoor(GripPress::new(slop as f32, grip_width as f32))
    }

    /// True if on the grip: time the press.
    #[napi(catch_unwind)]
    pub fn down(&mut self, x: f64, y: f64, strip_width: f64) -> bool {
        self.0.down(x as f32, y as f32, strip_width as f32)
    }

    #[napi(catch_unwind)]
    pub fn moved(&mut self, x: f64, y: f64) {
        self.0.moved(x as f32, y as f32);
    }

    #[napi(catch_unwind)]
    pub fn end(&mut self) {
        self.0.end();
    }

    /// True, once, if the hold counts.
    #[napi(catch_unwind)]
    pub fn fire(&mut self) -> bool {
        self.0.fire()
    }
}

/// Floated by the docked grip: the spot that keeps the grip ([grip_x], [grip_y] in the keyboard) under the finger.
#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
#[allow(clippy::too_many_arguments)]
pub fn floating_under_finger(
    x: f64,
    y: f64,
    grip_x: f64,
    grip_y: f64,
    w: f64,
    h: f64,
    room_w: f64,
    room_h: f64,
) -> crate::style_door::FloatSpot {
    let s: Spot = floating::under_finger(
        (x as f32, y as f32),
        (grip_x as f32, grip_y as f32),
        (w as f32, h as f32),
        room_w as f32,
        room_h as f32,
    );
    crate::style_door::FloatSpot { x: f64::from(s.x), y: f64::from(s.y) }
}

/// Docked to floating along one axis: the scale it starts at and the pivot (px in it) that scale is about.
#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn floating_shrink(from: f64, from_size: f64, to: f64, to_size: f64) -> Vec<f64> {
    let (from, from_size, to, to_size) = (from as f32, from_size as f32, to as f32, to_size as f32);
    vec![f64::from(floating::start_scale(from_size, to_size)), f64::from(floating::pivot(from, from_size, to, to_size))]
}

object! {
    /// The floating frame: its corners (`round`: half its height), border, shadow (0 elevation: none; the colour where
    /// the theme gives one); and the strip: its ground (none: the keyboard's), grip and icons.
    pub struct WindowLook {
        pub radius_dp: f64,
        pub round: bool,
        pub border_dp: f64,
        pub border_color: u32,
        pub elevation_dp: f64,
        pub shadow_color: Option<u32>,
        pub handle_fill: Option<u32>,
        pub grip_color: u32,
        pub icon_color: u32,
        pub grip_width_dp: f64,
        pub grip_height_dp: f64,
    }
}

/// [scenes] as the window's (Android's `SceneWindow.scenes`) with `dark` where the theme is read dark; [top]: the strip
/// over the bar. None for a theme not read.
pub fn window_look(theme: &ThemeText, scenes: Vec<String>, top: bool) -> Option<WindowLook> {
    let t = wire::theme_of(theme)?;
    let set: Set = scenes.into_iter().collect();
    let looks = WindowLooks::new(Cascades::new(t));
    Some(look_of(&looks.frame(&set), &looks.handle(&set, top)))
}

object! {
    /// The system's row of buttons under a docked keyboard: the ground drawn there, its buttons black or
    /// white, and what the bottom padding over it goes on in from the keys.
    pub struct SystemRowLook {
        pub ground: u32,
        pub under_keys: u32,
        pub dark_buttons: bool,
    }
}

/// [scenes] as [window_look]'s; [base]: the keyboard's ground. None for a theme not read.
pub fn system_row_look(theme: &ThemeText, scenes: Vec<String>, base: u32) -> Option<SystemRowLook> {
    let looks = WindowLooks::new(Cascades::new(wire::theme_of(theme)?));
    let scenes: Set = scenes.into_iter().collect();
    let under_keys = looks.under_keys(&scenes, Argb(base as i32));
    // laid over it: the system takes no colour that is clear through
    let ground = looks.navbar(&scenes).map_or(under_keys, |c| Argb(over(c.0, under_keys.0)));
    Some(SystemRowLook {
        ground: ground.0 as u32,
        under_keys: under_keys.0 as u32,
        dark_buttons: dark_buttons_on(ground),
    })
}

fn look_of(f: &Frame, h: &Handle) -> WindowLook {
    let argb = |c: youmo_scene::theme::colors::Argb| c.0 as u32;
    WindowLook {
        radius_dp: f.radius_dp,
        round: f.round,
        border_dp: f.border.as_ref().map_or(0.0, |b| b.width_dp),
        border_color: f.border.as_ref().map_or(0, |b| argb(b.color)),
        elevation_dp: f.elevation_dp,
        shadow_color: f.shadow_color.map(argb),
        handle_fill: h.fill.map(argb),
        grip_color: argb(h.color),
        icon_color: argb(h.icon_color),
        grip_width_dp: h.width_dp,
        grip_height_dp: h.height_dp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn let_go_pushed_past_the_bottom_it_docks() {
        let mut d = FloatingDrag::new(8.0);
        d.start(0.0);
        let (size, room) = ((300.0, 200.0), (400.0, 600.0));
        let up = drag_step(&mut d, 50.0, 100.0, -10.0, size, room, true);
        assert!(!up.in_zone && up.grows_down);
        let low = drag_step(&mut d, 50.0, 90.0, 500.0, size, room, true);
        assert_eq!(low.top, 400.0, "stops at the room's bottom");
        assert!(low.in_zone, "having been above, the bottom is the zone");
        assert!(!low.grows_down, "at the bottom it grows up");
        let back = drag_step(&mut d, 50.0, 400.0, -300.0, size, room, true);
        assert!(!back.in_zone, "the push given back first, then up");
    }

    #[test]
    fn the_system_s_row_goes_by_what_is_under_it() {
        let row = |styles: &str| {
            let pixel =
                youmo_scene::built_in::theme("pixel").unwrap().replace("</theme>", &format!("{styles}</theme>"));
            let theme = ThemeText::new(pixel, false, Default::default(), None);
            let look = system_row_look(&theme, vec![], 0xffee_eff3).expect("the theme reads");
            (look.ground, look.under_keys, look.dark_buttons)
        };
        let fill = |c: &str| format!("<style select=\"keyboard\" fill=\"{c}\"/>");
        assert_eq!(
            row(&fill("transparent")),
            (0xffee_eff3, 0xffee_eff3, true),
            "nothing laid: the keyboard's own ground"
        );
        assert_eq!(row(&fill("#202124")), (0xff20_2124, 0xff20_2124, false), "what the keys end on");
        assert!(row(&fill("#808080")).2, "a mid grey's black buttons stand out more");
        let own = format!("{}<style select=\"navbar\" color=\"#112233\"/>", fill("#eeeeee"));
        assert_eq!(row(&own), (0xff11_2233, 0xffee_eeee, false), "the theme's own first, over the row alone");
        let clear = |c: &str| format!("{}<style select=\"navbar\" color=\"{c}\"/>", fill("#eeeeee"));
        assert_eq!(row(&clear("#00112233")).0, 0xffee_eeee, "a clear one shows what is under it");
        assert_eq!(row(&clear("#80000000")).0, 0xff76_7676, "a half clear one over it");
    }

    #[test]
    fn the_theme_s_window_look_is_read() {
        let pixel: String = youmo_scene::built_in::theme("pixel").unwrap().into();
        let t = ThemeText::new(pixel, true, Default::default(), None);
        let look = window_look(&t, vec!["dark".into()], false).expect("pixel reads");
        assert!(look.elevation_dp > 0.0, "the default shadow");
        assert!(look.handle_fill.is_none(), "at the bottom the keyboard's own ground");
        assert!(window_look(&t, vec!["dark".into()], true).unwrap().handle_fill.is_some(), "on top a shade of the bar");
    }
}
