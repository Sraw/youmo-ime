//! The theme's pet as Kotlin's ime-core has it: its two settings, where it stands and its touches (parity/panels/). A place's shares are their bits.

#[path = "keys/choices.rs"]
#[allow(dead_code)]
mod choices;
mod keys;

use choices::{constant, named};
use keys::{or_null, said, same};
use youmo_board::notice_place::Frame;
use youmo_board::pet_place::{self, Dock, Place, Room, Spot, Theme};
use youmo_board::pet_stores::{self, Gesture, PetActions, PetSpots, Where as Screen};
use youmo_board::pet_touch::{self, Act, Edge, PetTouchGate, PetTouchOwner, Where, drawn, hit_shape};
use youmo_board::shortcut::KeyCommand;

fn num<T: std::str::FromStr>(s: &str) -> T {
    s.parse().ok().unwrap()
}

fn told(s: Option<Spot>) -> String {
    or_null(s.map(|s| format!("{:x} {:x}", s.x.to_bits(), s.y.to_bits())))
}

fn dragged_to(x: &str, y: &str) -> Option<Spot> {
    (x != "-").then(|| Spot { x: num(x), y: num(y) })
}

#[test]
fn settings_as_kotlin() {
    same("panels/pet-offered", |_| {
        vec![pet_stores::offered().into_iter().map(KeyCommand::key).collect::<Vec<_>>().join(" ")]
    });
    same("panels/pet-actions", |f| {
        let state = |s: &PetActions| {
            let runs = Gesture::ALL.map(|g| or_null(s.get(g).map(KeyCommand::key))).join(" ");
            said![s.newer(), s.is_empty(), runs, s.serialize()]
        };
        let mut actions = PetActions::parse(f[0]);
        let mut out = state(&actions);
        actions.set(named(&Gesture::ALL, f[1]).unwrap(), KeyCommand::of_key(f[2]));
        out.extend(state(&actions));
        out
    });
    same("panels/pet-spots", |f| {
        let screens = [(false, false), (false, true), (true, false), (true, true)];
        let state = |s: &PetSpots| {
            let spots = screens.map(|(landscape, floating)| told(s.get(Screen { landscape, floating })));
            said![s.newer(), s.is_empty(), format!("[{}]", spots.join(", ")), s.serialize()]
        };
        let mut spots = PetSpots::parse(f[0]);
        let mut cleared = spots.clone();
        cleared.clear();
        let at = Screen { landscape: f[1] == "1", floating: f[2] == "1" };
        let mut out = said![at.id(), cleared.serialize()];
        out.extend(state(&spots));
        spots.set(at, dragged_to(f[3], f[4]));
        out.extend(state(&spots));
        out
    });
}

fn room(f: &[&str]) -> Room {
    let [left, top, right, room, size] = [0, 1, 2, 3, 4].map(|i| num(f[i]));
    Room { keys: Frame { left, top, right, bottom: top + 300 }, top: room, size }
}

#[test]
fn place_as_kotlin() {
    same("panels/pet-place", |f| {
        let room = room(f);
        let theme = Theme { start: f[5] == "1", offset_x: num(f[6]), sink: num(f[7]) };
        let dock = Dock { left: num(f[12]), right: num(f[13]), slot: num(f[14]), gap: num(f[15]) };
        match room.place(theme, dragged_to(f[8], f[9]), num(f[10]), f[11] == "1", &dock) {
            Place::Above { left, top, sink, room_left } => {
                said![left, top, sink, or_null(room_left), told(Some(room.spot(left, top, num(f[10]), 0)))]
            }
            Place::BarEnd { left } => {
                said![left, dock.left_of(room.size, left), dock.room(room.size), dock.fits(room.size)]
            }
        }
    });
    same("panels/pet-drag", |f| {
        let room = room(f);
        let (x, y, sink_max, snap) = (num(f[5]), num(f[6]), num(f[7]), num(f[8]));
        let (left, top) = room.dragged(x, y, sink_max);
        let spot = |x, y| told(Some(room.spot(x, y, sink_max, snap)));
        said![left, top, spot(x, y), spot(left, top)]
    });
    same("panels/pet-nudge", |f| {
        said![told(room(f).nudged(Spot { x: num(f[5]), y: num(f[6]) }, num(f[7]), num(f[8])))]
    });
    same("panels/pet-covers", |f| {
        let frame = Frame { left: num(f[0]), top: num(f[1]), right: num(f[2]), bottom: num(f[3]) };
        said![pet_place::covers(&frame, num(f[4]), num(f[5]), num(f[6]))]
    });
}

const EDGES: [Edge; 6] = [Edge::Down, Edge::PointerDown, Edge::Move, Edge::Up, Edge::PointerUp, Edge::Cancel];
const WHERE: [Where; 3] = [Where::Above, Where::Unplaced, Where::OverKeys];

fn new_gate() -> PetTouchGate {
    PetTouchGate::new(7.0, 400, 300)
}

// a double tap set: down, moves and the lift or the long press asked in the order the platforms ask, the wait's timer too
#[test]
fn a_tap_whose_second_was_none_runs_before_what_that_does() {
    use Act::{Double, Drop, None, Swipe, Tap};
    // the second finger down at 100, the tap lifted at 0; when it moves away, is held, lifts; what each asked runs
    let run = |moves: Option<i64>, held: Option<bool>, up: i64| {
        let mut g = new_gate();
        g.down(-50, (0.0, 0.0), Option::None, false);
        assert_eq!(g.up(0, (0.0, 0.0), true), Act::Wait);
        assert!(g.down(100, (0.0, 0.0), Option::None, false));
        let (mut ran, mut at) = (Vec::new(), (0.0, 0.0));
        for now in 101..=up {
            if moves == Some(now) {
                at = (50.0, 0.0);
                g.moved(at);
                ran.push(g.timeout(now));
            }
            if now == 300 {
                ran.push(g.timeout(now));
            }
            if let Some(lifts) = held.filter(|_| now == 500) {
                g.held(now, lifts);
                ran.push(g.timeout(now));
            }
        }
        if !g.lifted() {
            g.moved(at);
            ran.push(g.timeout(up));
        }
        ran.push(g.up(up, at, true));
        ran.retain(|&a| a != None);
        ran
    };
    assert_eq!(run(Option::None, Option::None, 200), [Double]);
    assert_eq!(run(Option::None, Option::None, 380), [Double], "its lift after the wait");
    assert_eq!(run(Some(350), Option::None, 380), [Tap, Swipe]);
    assert_eq!(run(Some(380), Option::None, 380), [Tap, Swipe]);
    assert_eq!(run(Some(150), Option::None, 380), [Tap, Swipe], "the wait's own end");
    assert_eq!(run(Option::None, Some(true), 600), [Tap, Drop]);
    assert_eq!(run(Option::None, Some(false), 600), [Tap], "a corner's, not to be lifted");
}

#[test]
fn touches_as_kotlin() {
    let (mut gate, mut clock) = (new_gate(), 0);
    same("panels/pet-gate", |f| {
        if f[0] == "new" {
            (gate, clock) = (new_gate(), 0);
            return said![""];
        }
        let op: Vec<&str> = f[0].split(' ').collect();
        clock += num::<i64>(op[0]);
        let at = || (num(op[2]), num(op[3]));
        let did = match op[1] {
            "down" => gate.down(clock, at(), op[4].parse().ok().map(|ago: i64| clock - ago), op[5] == "1").to_string(),
            "move" => {
                gate.moved(at());
                String::new()
            }
            "held" => gate.held(clock, op[2] == "1").to_string(),
            "up" => constant(gate.up(clock, at(), op[4] == "1")),
            "timeout" => constant(gate.timeout(clock)),
            _ => {
                gate.cancel();
                String::new()
            }
        };
        said![did, gate.lifted()]
    });
    let mut owner = PetTouchOwner::new(new_gate());
    same("panels/pet-owner", |f| {
        if f[0] == "new" {
            (owner, clock) = (PetTouchOwner::new(new_gate()), 0);
            return said![""];
        }
        let op: Vec<&str> = f[0].split(' ').collect();
        clock += num::<i64>(op[0]);
        let edge = named(&EDGES, op[2]);
        let did = match op[1] {
            "arriving" => {
                owner.arriving(edge.unwrap(), num(op[3]));
                String::new()
            }
            "handed" => owner.handed_on(edge.unwrap(), num(op[3]), clock).to_string(),
            "key" => {
                owner.running = op[2] == "1";
                let runs = owner.key(clock);
                owner.running = false;
                runs.to_string()
            }
            _ => {
                let on_it = op[3] == "1" && op[4] == "1";
                constant(owner.down(clock, (0.0, 0.0), num(op[2]), on_it, named(&WHERE, op[5]).unwrap()))
            }
        };
        said![did, owner.fingers(), owner.finger().unwrap_or(-1)]
    });
    same("panels/pet-takes", |f| {
        said![pet_touch::takes(named(&WHERE, f[0]).unwrap(), f[1] == "1", f[2] == "1", f[3] == "1")]
    });
    same("panels/pet-shape", |f| {
        let grid = choices::list(f[1], '/');
        let rows = if f[1].is_empty() { 0 } else { f[1].split("/").count() };
        let cells = hit_shape(num(f[0]), rows as i32, |c, r| grid[r as usize].as_bytes()[c as usize] == b'#');
        let shape: Vec<String> =
            cells.iter().map(|c| format!("{} {} {} {}", c.left, c.top, c.right, c.bottom)).collect();
        said![shape.join("|"), drawn(&cells, num(f[2]), num(f[3]), num(f[4]))]
    });
}
