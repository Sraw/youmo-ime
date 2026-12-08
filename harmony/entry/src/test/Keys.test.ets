import { describe, expect, it } from '@ohos/hypium';
import { nineSend, returnFace, separating, shownBoard } from '../main/ets/ime/KeyRules';
import { OwnEdits, deletionOf } from '../main/ets/ime/OwnEdits';
import { Fingers, KeyRepeat, Timers } from '../main/ets/ime/Touches';

// the keys' canvas as the page drives it: a finger's key by its id, typed when let go
class Board {
  readonly fingers: Fingers = new Fingers();
  private held: string | undefined = undefined;
  typed: string = '';

  down(id: number, key: string): void {
    if (this.fingers.down(id)) {
      this.letGo();
    }
    this.held = key;
  }

  up(id: number): void {
    if (this.fingers.up(id)) {
      this.letGo();
    }
  }

  private letGo(): void {
    this.typed += this.held ?? '';
    this.held = undefined;
  }
}

// timers run by hand: each pending one by its id
class HandTimers implements Timers {
  private next: number = 1;
  readonly pending: Map<number, () => void> = new Map();
  readonly repeating: Set<number> = new Set();

  later(f: () => void, ms: number): number {
    const id = this.next++;
    this.pending.set(id, f);
    return id;
  }

  every(f: () => void, ms: number): number {
    const id = this.later(f, ms);
    this.repeating.add(id);
    return id;
  }

  stop(id: number): void {
    this.pending.delete(id);
    this.repeating.delete(id);
  }

  // every pending timer fires once; a repeating one stays
  tick(): void {
    Array.from(this.pending.entries()).forEach((e: [number, () => void]) => {
      if (!this.repeating.has(e[0])) {
        this.pending.delete(e[0]);
      }
      e[1]();
    });
  }
}

function code(digit: number): string | null {
  return `code${digit}`;
}

export default function keysTest() {
  describe('Fingers', () => {
    it('two_thumbs_over_each_other_type_both_in_the_order_pressed', 0, () => {
      const b = new Board();
      // n held, i pressed, n lifted, i lifted: ni, not i
      b.down(1, 'n');
      b.down(2, 'i');
      b.up(1);
      b.up(2);
      expect(b.typed).assertEqual('ni');
      // i lifted before n: still ni
      const c = new Board();
      c.down(1, 'n');
      c.down(2, 'i');
      c.up(2);
      c.up(1);
      expect(c.typed).assertEqual('ni');
    });

    it('the_first_fingers_moves_are_nobodys_once_another_is_down', 0, () => {
      const f = new Fingers();
      f.down(1);
      expect(f.holds(1)).assertTrue();
      expect(f.down(2)).assertTrue();
      expect(f.holds(1)).assertFalse();
      expect(f.holds(2)).assertTrue();
    });

    it('one_finger_at_a_time_lets_nothing_go_early', 0, () => {
      const f = new Fingers();
      expect(f.down(1)).assertFalse();
      expect(f.up(1)).assertTrue();
      expect(f.down(1)).assertFalse();
      expect(f.up(2)).assertFalse();
      expect(f.cancel()).assertTrue();
      expect(f.cancel()).assertFalse();
    });
  });

  describe('KeyRepeat', () => {
    it('acts_at_the_press_then_again_after_the_pause', 0, () => {
      const t = new HandTimers();
      const r = new KeyRepeat(t, 400, 60);
      let acts = 0;
      r.start(() => acts++, () => true);
      expect(acts).assertEqual(1);
      t.tick();
      expect(acts).assertEqual(1);
      t.tick();
      t.tick();
      expect(acts).assertEqual(3);
      r.stop();
      t.tick();
      expect(acts).assertEqual(3);
      expect(r.running()).assertFalse();
    });

    it('stops_by_itself_once_its_field_is_gone', 0, () => {
      const t = new HandTimers();
      const r = new KeyRepeat(t, 400, 60);
      let acts = 0;
      let field = true;
      r.start(() => acts++, () => field);
      t.tick();
      t.tick();
      expect(acts).assertEqual(2);
      // the canvas taken down or the field ended: no lift seen, and the next field is not deleted from
      field = false;
      t.tick();
      t.tick();
      expect(acts).assertEqual(2);
      expect(r.running()).assertFalse();
      expect(t.pending.size).assertEqual(0);
    });
  });

  describe('KeyRules', () => {
    it('the_nine_keys_give_way_to_the_26_where_keys_type_themselves', 0, () => {
      expect(shownBoard('Text', true, false, false)).assertEqual('Nine');
      // a password's, an email's, an address's field
      expect(shownBoard('Text', true, false, true)).assertEqual('Text');
      expect(shownBoard('Text', true, true, false)).assertEqual('Text');
      expect(shownBoard('Text', false, false, false)).assertEqual('Text');
      expect(shownBoard('Symbol', true, false, false)).assertEqual('Symbol');
    });

    it('fen_ci_is_in_shifts_place_only_while_pinyin_is_typed', 0, () => {
      expect(separating(false, 'ni')).assertTrue();
      expect(separating(false, '')).assertFalse();
      expect(separating(true, 'ni')).assertFalse();
    });

    it('a_nine_key_sends_its_code_while_typing_and_itself_idle', 0, () => {
      expect(nineSend('6', false, false, code)).assertEqual('code6');
      expect(nineSend('6', true, false, code)).assertEqual('code6');
      expect(nineSend('1', true, false, code)).assertEqual("'");
      expect(nineSend('1', false, false, code)).assertEqual(',');
      expect(nineSend('0', false, false, code)).assertEqual('0');
      expect(nineSend('0', true, false, code)).assertEqual('code0');
      // the engine has none for it: the digit
      expect(nineSend('6', false, false, (d: number) => null)).assertEqual('6');
      // a plain field's digits are digits
      expect(nineSend('6', false, true, code)).assertEqual('6');
      expect(nineSend('1', false, true, code)).assertEqual('1');
    });

    it('return_shows_the_fields_action_but_plain_return_while_typing', 0, () => {
      expect(returnFace('search', false).icon).assertEqual('search');
      expect(returnFace('search', false).label).assertEqual('搜索');
      expect(returnFace('send', false).icon).assertEqual('send');
      expect(returnFace('search', true).icon).assertEqual('enter');
      expect(returnFace('enter', false).icon).assertEqual('enter');
      expect(returnFace('whatever', false).label).assertEqual('回车');
    });
  });

  describe('OwnEdits', () => {
    it('a_delete_then_insert_moves_the_cursor_twice_both_its_own', 0, () => {
      const e = new OwnEdits();
      // 你好 → 😀 at 2: deleted to 0, inserted to 2
      e.edit(() => 2, 2, 2);
      expect(e.own(0, 0)).assertTrue();
      expect(e.own(2, 2)).assertTrue();
      // told again where it stays: still its own
      expect(e.own(2, 2)).assertTrue();
      // back to where it passed: the user's
      expect(e.own(0, 0)).assertFalse();
    });

    it('a_place_passed_twice_and_told_once_is_not_kept_past_a_moment', 0, () => {
      let t = 0;
      const e = new OwnEdits(() => t);
      // at 5: 你 in (6), deleted (5), 你 in again (6); the field tells the last 6 alone
      e.edit(() => 5, 0, 1);
      e.edit(() => 5, 1, 0);
      e.edit(() => 5, 0, 1);
      expect(e.own(6, 6)).assertTrue();
      t = 1500;
      // the user's move back to 5 later is theirs; where the cursor stays is still the edits'
      expect(e.own(6, 6)).assertTrue();
      expect(e.own(5, 5)).assertFalse();
    });

    it('where_an_edit_leaves_the_cursor_is_reckoned_not_read', 0, () => {
      // the field reads where the cursor was until it has applied the edit: 1, though 你 went in at 1
      const e = new OwnEdits();
      e.edit(() => 1, 0, 1);
      expect(e.own(2, 2)).assertTrue();
    });

    it('edits_quicker_than_the_field_chain_on_the_last', 0, () => {
      const e = new OwnEdits();
      let reads = 0;
      const at = (): number => {
        reads++;
        return 5;
      };
      e.edit(at, 0, 1);
      e.edit(at, 0, 1);
      e.edit(at, 1, 0);
      expect(reads).assertEqual(1);
      expect(e.own(6, 6)).assertTrue();
      expect(e.own(7, 7)).assertTrue();
      expect(e.own(6, 6)).assertTrue();
    });

    it('a_move_elsewhere_or_a_selection_is_the_users', 0, () => {
      const e = new OwnEdits();
      e.edit(() => 2, 0, 1);
      expect(e.own(1, 1)).assertFalse();
      expect(e.own(3, 3)).assertFalse();
      e.edit(() => 2, 0, 1);
      expect(e.own(3, 5)).assertFalse();
    });

    it('the_last_place_alone_skips_those_before', 0, () => {
      const e = new OwnEdits();
      // the field told only where it ended (the two moves at once)
      e.edit(() => 2, 2, 2);
      expect(e.own(2, 2)).assertTrue();
      expect(e.own(0, 0)).assertFalse();
    });
  });

  describe('deletionOf', () => {
    it('counts_code_points_as_the_engine', 0, () => {
      expect(deletionOf('a😀', 1).count).assertEqual(1);
      expect(deletionOf('a😀', 1).length).assertEqual(2);
      expect(deletionOf('a😀', 2).count).assertEqual(2);
      expect(deletionOf('你好', 2).length).assertEqual(2);
      // two emoji in a row: one each
      expect(deletionOf('😀😀', 2).count).assertEqual(2);
      expect(deletionOf('😀😀', 1).length).assertEqual(2);
    });

    it('a_combining_mark_is_its_own', 0, () => {
      expect(deletionOf('e\u0301', 1).count).assertEqual(1);
      expect(deletionOf('e\u0301', 1).length).assertEqual(1);
      expect(deletionOf('e\u0301', 2).count).assertEqual(2);
    });

    it('an_emoji_sequence_is_one_and_goes_whole', 0, () => {
      const family = '👨\u200d👩\u200d👧';
      expect(deletionOf('a' + family, 5).count).assertEqual(1);
      expect(deletionOf('a' + family, 5).length).assertEqual(family.length);
      expect(deletionOf('a' + family, 6).count).assertEqual(2);
      // ending inside it: the whole of it
      expect(deletionOf('a' + family, 2).count).assertEqual(1);
      expect(deletionOf('a' + family, 2).length).assertEqual(family.length);
      expect(deletionOf('x👍🏽', 2).count).assertEqual(1);
      expect(deletionOf('x🇨🇳', 2).count).assertEqual(1);
      expect(deletionOf('x1\ufe0f\u20e3', 3).count).assertEqual(1);
      expect(deletionOf('x❤\ufe0f', 2).count).assertEqual(1);
      // flags pair up from the start
      expect(deletionOf('🇨🇳🇯🇵', 2).count).assertEqual(1);
    });

    it('what_is_read_may_begin_inside_a_pair', 0, () => {
      expect(deletionOf('\ude00a', 1).count).assertEqual(1);
      expect(deletionOf('\ude00a', 1).length).assertEqual(1);
    });

    it('fewer_before_the_cursor_than_asked_is_the_engines_count', 0, () => {
      expect(deletionOf('a', 3).count).assertEqual(3);
      expect(deletionOf('', 2).length).assertEqual(2);
    });
  });
}
