import { describe, expect, it } from '@ohos/hypium';
import type { KeyTap, WordOffer } from 'libyoumo_ohos.so';
import { Offered, WordOffers } from '../main/ets/ime/WordOffers';
import { acts, AutoCaps, capsWanted, extraKey, keypadBy, labelledMarks, Marks, listShown, nineSend, returnFace, scrollList, semicolonKey, separating, shownBoard, strokeBy, swipedBy, tapOn, typedBy, typedOf, TypingKey } from '../main/ets/ime/KeyRules';
import { ENGLISH, PINYIN, SHUANGPIN, STROKE } from '../main/ets/common/InputMethods';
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
  describe('tapOn', () => {
    const keys = ['q', 'w', ';', '2', 'sym:BackSpace'].map((send: string, i: number) =>
      ({ send: send, left: 80 * i + 0.4, top: 0, right: 80 * i + 80, bottom: 112 } as TypingKey));
    it('lettersWithTheFingersPlaceInVp', 0, () => {
      const tap = tapOn(keys, 1, 150, 50, 2, false, false);
      expect(JSON.stringify(tap)).assertEqual(JSON.stringify(
        { chars: 'qw', boxes: [0, 0, 40, 56, 40, 0, 80, 56], hit: 1, x: 75, y: 25 } as KeyTap));
      expect(tapOn(keys, 1, 150, 50, 2, false, true)?.chars).assertEqual('qw;');
    });
    it('theNineKeysDigitsAndNoTapOnAnother', 0, () => {
      expect(tapOn(keys, 3, 250, 50, 2, true, false)?.chars).assertEqual('2');
      expect(tapOn(keys, 3, 250, 50, 2, false, false)).assertUndefined();
      expect(tapOn(keys, 4, 330, 50, 2, false, false)).assertUndefined();
    });
  });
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
      expect(shownBoard('Text', PINYIN, true, 'Xiaohe', false)).assertEqual('Nine');
      // a password's, an email's, an address's field
      expect(shownBoard('Text', PINYIN, true, 'Xiaohe', true)).assertEqual('Text');
      expect(shownBoard('Text', ENGLISH, true, 'Xiaohe', false)).assertEqual('Text');
      expect(shownBoard('Text', PINYIN, false, 'Luan17', false)).assertEqual('Text');
      expect(shownBoard('Text', SHUANGPIN, true, 'Xiaohe', false)).assertEqual('Text');
      expect(shownBoard('Text', SHUANGPIN, false, 'Luan17', false)).assertEqual('Luan17');
      expect(shownBoard('Text', SHUANGPIN, false, 'Luan17', true)).assertEqual('Text');
      expect(shownBoard('Text', STROKE, true, 'Xiaohe', false) + shownBoard('Text', STROKE, true, 'Xiaohe', true)).assertEqual('StrokeText');
      expect(strokeBy('action:stroke-any')).assertEqual('any');
      expect(strokeBy('action:paste')).assertUndefined();
      expect(typedOf('h', 'key', true).key).assertUndefined();
      expect(semicolonKey(SHUANGPIN, 'MS') && !semicolonKey(SHUANGPIN, 'Xiaohe') && !semicolonKey(PINYIN, 'MS')).assertTrue();
      expect(shownBoard('Symbol', PINYIN, true, 'Xiaohe', false)).assertEqual('Symbol');
    });

    it('fen_ci_is_in_shifts_place_only_while_pinyin_is_typed', 0, () => {
      expect(separating(PINYIN, 'ni') && separating(SHUANGPIN, 'ni')).assertTrue();
      expect(separating(PINYIN, '')).assertFalse();
      expect(separating(ENGLISH, 'ni')).assertFalse();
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

    it('a_nine_keys_digit_swiped_to_or_held_goes_as_a_keypads', 0, () => {
      // not the digit's own key: the engine would spell by it
      expect(typedOf('8', 'keypad:8', true).key).assertEqual('keypad:8');
      expect(typedOf('8', 'keypad:8', true).plain).assertEqual('8');
      // a nine key's letter is text, another board's the engine's key
      expect(typedOf('t', 'key', true).key).assertUndefined();
      expect(typedOf('t', 'key', false).key).assertEqual('t');
      expect(typedOf('，', 'as-is', false).key).assertUndefined();
      expect(typedOf('.com', 'key', false).plain).assertEqual('.com');
    });

    it('a_layouts_action_types_by_itself_whatever_its_role', 0, () => {
      expect(typedBy('sym:BackSpace')?.key).assertEqual('backspace');
      expect(typedBy('sym:Return')?.key).assertEqual('enter');
      expect(typedBy('a')?.key).assertEqual('a');
      // one character of two UTF-16 units
      expect(typedBy('😀')?.key).assertEqual('😀');
      // written text goes past the engine, which would make , a ， and 1 a pick
      expect(typedBy('commit:,')?.key).assertUndefined();
      expect(typedBy('commit:,')?.plain).assertEqual(',');
      expect(typedBy('keypad:1')?.key).assertEqual('keypad:1');
      expect(typedBy('keypad:1')?.plain).assertEqual('1');
      expect(typedBy('sym:1')?.key).assertEqual('1');
      expect(typedBy('shortcut:paste')).assertUndefined();
      expect(keypadBy('sym:KP_7')).assertEqual('7');
      expect(keypadBy('sym:KP_Decimal')).assertEqual('.');
      expect(keypadBy('sym:KP_Enter')).assertUndefined();
      // a command's name is no text
      expect(swipedBy('shortcut:paste')).assertUndefined();
      expect(swipedBy('sym:Return')).assertUndefined();
      expect(swipedBy('commit:ok')?.plain).assertEqual('ok');
      expect(acts('send', 'layout:Symbol') && acts('swipe-up', '1') && acts('double-tap', 'caps:lock')).assertTrue();
      expect(acts('send', 'shortcut:paste') || acts('long-press', 'a') || acts('swipe-up', 'lang')).assertFalse();
      expect(listShown(new Array<string>(4000).fill('a')).length).assertEqual(64);
    });

    it('a_scroll_columns_list_is_the_address_fields_there', 0, () => {
      expect(scrollList('number', 'text')[0]).assertEqual('+');
      expect(scrollList('number', 'url')[0]).assertEqual('/');
      expect(scrollList(undefined, 'email')[0]).assertEqual('@');
      expect(scrollList(undefined, 'text')[0]).assertEqual(',');
    });

    // TextUtils.getCapsMode's rules; 1 words, 2 sentences, 3 characters
    it('a_sentences_start_wants_a_capital_where_the_field_asks_for_one', 0, () => {
      const at = (before: string): boolean => capsWanted(2, before);
      expect(at('') && at('  ') && at('Hi.\n') && at('Hi. ') && at('Why? ') && at('"Go!" ') && at('Hi. (') && at('"')).assertTrue();
      expect(at('Hi') || at('Hi ') || at('Hi.') || at('e.g. ') || at('Hi, ')).assertFalse();
      expect(capsWanted(1, 'Hi ') && !capsWanted(1, 'Hi')).assertTrue();
      expect(capsWanted(3, 'Hi')).assertTrue();
      expect(capsWanted(0, '') || capsWanted(9, '')).assertFalse();
    });

    it('automatic_shift_goes_off_as_the_cursor_leaves_but_the_users_stays', 0, () => {
      const caps = new AutoCaps();
      expect(caps.next('none', true)).assertEqual('once');
      expect(caps.next('once', false)).assertEqual('none');
      expect(caps.next('once', false)).assertEqual('once');
      caps.next('none', true);
      caps.changed();
      expect(caps.next('once', false)).assertEqual('once');
      expect(caps.next('lock', false)).assertEqual('lock');
    });

    it('a_tables_extra_key_is_one_the_face_has_nowhere_else', 0, () => {
      expect(extraKey('*', ['*', '@'], false)).assertUndefined();
      expect(extraKey('*', ['*', '@'], true)).assertEqual('star');
      expect(extraKey('/;,.', ['*'], false)).assertEqual('semicolon');
      expect(extraKey('', [], true)).assertUndefined();
      expect(typedBy('code:U+F0104')?.key?.codePointAt(0)).assertEqual(0xF0104);
      expect(typedBy('code:U+F0104')?.plain).assertEqual('');
    });

    it('roots_on_the_keys_put_the_letter_in_the_corner', 0, () => {
      const marks: Marks = {
        shortcuts: { 'full/q:up': { 'symbol': '1' }, 'full/z:down': { 'icon': 'undo' }, 'comma:up': { 'symbol': '!' } }
      };
      const shown = labelledMarks(marks, false);
      expect(JSON.stringify(shown.shortcuts)).assertEqual('{"full/q:up":{"symbol":"q"},"full/z:down":{"icon":"undo"},"comma:up":{"symbol":"!"}}');
      expect(shown.charShortcuts === true && labelledMarks(marks, true).charShortcuts === false).assertTrue();
    });

    it('words_to_remember_show_after_a_pause_with_no_finger_down', 0, () => {
      const timers = new HandTimers();
      let field: string | null = '我叫张大山';
      let up = '';
      let seen = 0;
      const offers = new WordOffers(timers, {
        before: () => field,
        show: (w: Offered[]) => {
          up = w.map((o: Offered) => `${o.index}${o.word.text}`).join();
        },
        seen: (id: number) => {
          seen = id;
        }
      });
      const offer: WordOffer = { id: 3, words: [{ text: '大海', code: 'a' }, { text: '张大山', code: 'b' }] };
      offers.told(offer);
      offers.touched(true);
      expect(timers.pending.size).assertEqual(0);
      offers.touched(false);
      expect(up).assertEqual('');
      timers.tick();
      // the field's own alone, by its place in the offer
      expect(up).assertEqual('1张大山');
      offers.told(offer);
      expect(up).assertEqual('1张大山');
      timers.tick();
      expect(seen).assertEqual(3);
      offers.told(undefined);
      expect(up).assertEqual('');
      // a field not read shows none
      field = null;
      offers.told({ id: 4, words: offer.words });
      timers.tick();
      expect(up).assertEqual('');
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
}
