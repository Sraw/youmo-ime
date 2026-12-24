//! Between macOS's coordinates (points, up from the main screen's lower left corner) and the candidate window's (px,
//! down from the upper left corner of the screen it is on).

use crate::border::caught;

/// Left, bottom, width, height, in points.
#[derive(Clone, Copy, Debug, Default, PartialEq, uniffi::Record)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    fn holds(&self, x: f64, y: f64) -> bool {
        (self.x..=self.x + self.width).contains(&x) && (self.y..=self.y + self.height).contains(&y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct Display {
    pub area: Area,
    /// What the Dock and the menu bar leave of it: the window's.
    pub room: Area,
    pub scale: f64,
}

/// A line of text on a screen, in px from its room's upper left corner.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct Spot {
    pub display: u32,
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// Where the caret's line is. A program may tell of none (0, or somewhere on no screen): then where it was `last`, and
/// where that is not known the lower left corner of the program's window. None: on no screen at all.
#[uniffi::export]
pub fn mac_spot(caret: Area, last: Option<Area>, window: Option<Area>, displays: Vec<Display>) -> Option<Spot> {
    let corner = window.map(|w| Area { width: 0.0, height: 1.0, ..w });
    let find = || spot(&caret, &displays).or_else(|| spot(&last?, &displays)).or_else(|| spot(&corner?, &displays));
    caught(find).flatten()
}

/// The lower left corner, in points, of a window whose upper left is at `left`, `top` px of the display's room.
#[uniffi::export]
pub fn mac_corner(left: f64, top: f64, height: f64, display: Display) -> Area {
    let Display { room, scale, .. } = display;
    let corner =
        || Area { x: room.x + left / scale, y: room.y + room.height - (top + height) / scale, width: 0.0, height: 0.0 };
    caught(corner).unwrap_or_default()
}

fn spot(line: &Area, displays: &[Display]) -> Option<Spot> {
    let finite = [line.x, line.y, line.width, line.height].iter().all(|v| v.is_finite());
    let middle = line.y + line.height / 2.0;
    let at = displays.iter().position(|d| finite && line.height > 0.0 && d.area.holds(line.x, middle))?;
    let Display { room, scale, .. } = displays[at];
    let (x, y) = (|v: f64| (v - room.x) * scale, |v: f64| (room.y + room.height - v) * scale);
    Some(Spot {
        display: at as u32,
        left: x(line.x),
        top: y(line.y + line.height),
        right: x(line.x + line.width.max(0.0)),
        bottom: y(line.y),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn area(x: f64, y: f64, width: f64, height: f64) -> Area {
        Area { x, y, width, height }
    }

    // a plain one to the left of the main one, and higher
    fn two() -> Vec<Display> {
        let whole = |area, scale| Display { area, room: area, scale };
        vec![whole(area(0.0, 0.0, 1512.0, 982.0), 2.0), whole(area(-1920.0, 200.0, 1920.0, 1080.0), 1.0)]
    }

    #[test]
    fn a_line_is_in_px_of_its_own_screen() {
        let main = mac_spot(area(300.0, 500.0, 1.0, 18.0), None, None, two()).unwrap();
        assert_eq!(main, Spot { display: 0, left: 600.0, top: 928.0, right: 602.0, bottom: 964.0 });
        let left = mac_spot(area(-1900.0, 1200.0, 0.0, 20.0), None, None, two()).unwrap();
        assert_eq!(left, Spot { display: 1, left: 20.0, top: 60.0, right: 20.0, bottom: 80.0 });
        let corner = mac_corner(600.0, 972.0, 66.0, two()[0]);
        assert_eq!((corner.x, corner.y), (300.0, 463.0));
        let corner = mac_corner(20.0, 84.0, 30.0, two()[1]);
        assert_eq!((corner.x, corner.y), (-1900.0, 1166.0));
    }

    // the Dock at the left and a menu bar
    #[test]
    fn the_window_has_the_room_the_dock_leaves_of_the_lines_screen() {
        let of = Display { room: area(-1840.0, 200.0, 1840.0, 1055.0), ..two()[1] };
        let line = |x| mac_spot(area(x, 1200.0, 1.0, 20.0), None, None, vec![two()[0], of]).unwrap();
        assert_eq!((line(-1800.0).display, line(-1800.0).left, line(-1800.0).top), (1, 40.0, 35.0));
        assert_eq!(line(-1900.0).left, -60.0, "under the Dock, and still of this screen");
        let corner = mac_corner(40.0, 59.0, 30.0, of);
        assert_eq!((corner.x, corner.y), (-1800.0, 1166.0));
    }

    #[test]
    fn a_caret_on_no_screen_is_not_believed() {
        let (last, window) = (area(300.0, 500.0, 1.0, 18.0), area(100.0, 90.0, 800.0, 600.0));
        for wrong in [Area::default(), area(5000.0, 5000.0, 1.0, 18.0), area(f64::NAN, 1.0, 1.0, 18.0)] {
            let near = mac_spot(wrong, Some(last), Some(window), two());
            assert_eq!(near.map(|s| s.left), Some(600.0), "{wrong:?}");
            let corner = mac_spot(wrong, None, Some(window), two()).unwrap();
            assert_eq!((corner.left, corner.bottom), (200.0, 1784.0));
            assert_eq!(mac_spot(wrong, None, None, two()), None);
        }
        // the last one's screen taken away since
        assert_eq!(mac_spot(Area::default(), Some(last), None, two().split_off(1)), None);
    }
}
