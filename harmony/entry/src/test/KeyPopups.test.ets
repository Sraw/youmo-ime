import { describe, expect, it } from '@ohos/hypium';
import { CANCELLED, PopupFocus, PopupGrid, placesOf } from '../main/ets/ime/KeyPopups';
import { Box } from '../main/ets/ime/scene/SceneBytes';

// ime-core PopupFocusTest's: 九键's 2, A B C 2 a b c, the digit first in focus; @ ! " above, the @ over the digit
function nine(): PopupFocus {
  const f = new PopupFocus([[0, 1, 2, 3, 4, 5, 6], [-1, -1, 8, 7, 9, -1, -1]], 0, 3, 20, 25, 50, NaN);
  f.moveTo(0, 0);
  return f;
}

// PopupKeyboardUiTest's: keys 40 by 50, lifted 10, in 1000 by 600, over a key mid-screen
const OUTER = new Box(0, 0, 1000, 600);
const TRIGGER = new Box(480, 500, 520, 550);

function grid(count: number, split: number, inRow: number, opensOn: number, outer: Box): PopupGrid {
  const g = new PopupGrid(count, split, inRow, opensOn, 50, 10, outer, TRIGGER);
  g.place(40, 50, 10, outer, TRIGGER);
  return g;
}

function cellOf(g: PopupGrid, index: number): number[] {
  for (let r = 0; r < g.keyOrders.length; r++) {
    const c = g.keyOrders[r].indexOf(index);
    if (c >= 0) {
      return [r, c];
    }
  }
  return [];
}

export default function keyPopupsTest() {
  describe('PopupFocus', () => {
    it('a_step_moves_one_key_not_a_keys_width', 0, () => {
      const f = nine();
      expect(f.focused).assertEqual(3);
      expect(f.moveTo(5, 0)).assertEqual(3);
      expect(f.moveTo(20, 0)).assertEqual(4);
      expect(f.moveTo(60, 0)).assertEqual(6);
      expect(f.moveTo(-20, 0)).assertEqual(2);
      expect(f.moveTo(-60, 0)).assertEqual(0);
    });

    it('past_a_rows_end_the_finger_stays_on_its_last_key', 0, () => {
      const f = nine();
      expect(f.moveTo(500, 0)).assertEqual(6);
      expect(f.moveTo(-500, 0)).assertEqual(0);
      expect(f.moveTo(0, -500)).assertEqual(7);
    });

    it('an_empty_slot_picks_the_nearest_key_in_its_row', 0, () => {
      const f = nine();
      expect(f.moveTo(40, -25)).assertEqual(9);
      expect(f.moveTo(200, -25)).assertEqual(9);
      expect(f.moveTo(-60, -25)).assertEqual(8);
      expect(f.moveTo(0, -25)).assertEqual(7);
    });

    it('only_far_down_cancels', 0, () => {
      const f = nine();
      expect(f.moveTo(0, 40)).assertEqual(3);
      expect(f.moveTo(0, 51)).assertEqual(CANCELLED);
      expect(f.moveTo(0, 0)).assertEqual(3);
      expect(f.moveTo(900, -10)).assertEqual(6);
    });

    it('a_finger_on_the_line_between_two_keys_stays_on_one', 0, () => {
      const f = nine();
      expect(f.moveTo(12, 0)).assertEqual(3);
      expect(f.moveTo(14, 0)).assertEqual(4);
      expect(f.moveTo(8, 0)).assertEqual(4);
      expect(f.moveTo(6, 0)).assertEqual(3);
    });

    it('going_on_down_past_the_key_cancels', 0, () => {
      // pressed 10 above the key's bottom edge at y = 100: 11 down is off the key
      const f = new PopupFocus([[0, 1, 2]], 0, 1, 20, 25, 50, 100);
      expect(f.moveTo(40, 90)).assertEqual(1);
      expect(f.moveTo(60, 99)).assertEqual(2);
      expect(f.moveTo(40, 101)).assertEqual(CANCELLED);
      // the finger drifted 3 past the edge while the long press waited: only going on down cancels
      const drifted = new PopupFocus([[0, 1, 2]], 0, 1, 20, 25, 50, 100);
      expect(drifted.moveTo(40, 103)).assertEqual(1);
      expect(drifted.moveTo(60, 106)).assertEqual(2);
      expect(drifted.moveTo(40, 107)).assertEqual(CANCELLED);
    });
  });

  describe('placesOf', () => {
    it('a_row_is_placed_round_its_first', 0, () => {
      const p = placesOf(5, 2, 2, 7);
      expect([p.split, p.inRow, p.focus].join(',')).assertEqual('5,2,2');
    });

    it('a_first_past_the_row_centres_on_the_rows_middle', 0, () => {
      const p = placesOf(5, -1, 6, 7);
      expect([p.split, p.inRow, p.focus].join(',')).assertEqual('5,2,6');
    });

    it('a_list_of_no_row_has_none_to_centre_on', 0, () => {
      const p = placesOf(0, 0, 0, 2);
      expect([p.split, p.inRow, p.focus].join(',')).assertEqual('0,-1,0');
    });
  });

  describe('PopupGrid', () => {
    it('a_keys_own_is_under_the_finger_and_the_rest_round_it_as_listed', 0, () => {
      // A B C 2 a b c @ ! ": c a B 2 A C b, the 2 opened on, the @ over it, the symbols a row above
      const labels = ['A', 'B', 'C', '2', 'a', 'b', 'c', '@', '!', '"'];
      const g = grid(10, 7, 3, 3, OUTER);
      expect(g.keyOrders[0].map((i: number) => labels[i]).join(' ')).assertEqual('c a B 2 A C b');
      expect(g.opened).assertEqual(3);
      expect(cellOf(g, 7)[1]).assertEqual(cellOf(g, 3)[1]);
      expect([7, 8, 9].every((i: number) => cellOf(g, i)[0] === 1)).assertTrue();
      // the key in focus is centred over the trigger
      expect(g.left + 40 * g.focusColumn).assertEqual(TRIGGER.left + (TRIGGER.right - TRIGGER.left - 40) / 2);
    });

    it('the_keys_set_apart_are_rows_of_their_own_above_the_others', 0, () => {
      const g = grid(12, 5, -1, 0, OUTER);
      expect(g.rowCount).assertEqual(3);
      expect([0, 1, 2, 3, 4].every((i: number) => cellOf(g, i)[0] === 0)).assertTrue();
      expect([5, 6, 7, 8, 9, 10, 11].every((i: number) => cellOf(g, i)[0] >= 1)).assertTrue();
      expect(cellOf(g, 0)[1]).assertEqual(cellOf(g, 5)[1]);
      // above the key, its foot lifted off it
      expect(g.top).assertEqual(TRIGGER.top - 10 - 50 * 3);
    });

    it('rows_too_tall_for_the_room_above_get_wider', 0, () => {
      // room for one row of 50 above the key (60 - 10)
      const low = new Box(0, 440, 1000, 600);
      const g = new PopupGrid(8, 8, -1, 0, 50, 10, low, TRIGGER);
      expect(g.rowCount).assertEqual(1);
      expect(g.columns).assertEqual(8);
    });

    it('by_the_screens_edge_the_popup_stays_inside', 0, () => {
      const edge = new Box(0, 500, 40, 550);
      const g = new PopupGrid(5, 5, -1, 0, 50, 10, OUTER, edge);
      g.place(40, 50, 10, OUTER, edge);
      expect(g.left).assertEqual(0);
      expect(g.focusColumn).assertEqual(0);
    });
  });
}
