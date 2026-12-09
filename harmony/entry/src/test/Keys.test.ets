import { describe, expect, it } from '@ohos/hypium';
import type { KeyTap, WordOffer } from 'libyoumo_ohos.so';
import { Offered, WordOffers } from '../main/ets/ime/WordOffers';
import { acts, clockOf, extraKey, keypadBy, labelledMarks, Marks, marksOfWays, listShown, returnFace, scrollList, semicolonKey, separating, shownBoard, strokeBy, swipedBy, tapOn, typedBy, typedOf, TypingKey, letterSends, writtenOn } from '../main/ets/ime/KeyRules';
import { ENGLISH, PINYIN, SHUANGPIN } from '../main/ets/common/InputMethods';
import { Timers } from '../main/ets/ime/Touches';

class HandTimers implements Timers {
  private next: number = 1;
  readonly pending: Map<number, () => void> = new Map();

  later(f: () => void, ms: number): number {
    const id = this.next++;
    this.pending.set(id, f);
    return id;
  }

  stop(id: number): void {
    this.pending.delete(id);
  }

  // every pending timer fires once
  tick(): void {
    Array.from(this.pending.entries()).forEach((e: [number, () => void]) => {
      this.pending.delete(e[0]);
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
      const tap = tapOn(keys, 1, 150, 50, 2, letterSends(false));
      expect(JSON.stringify(tap)).assertEqual(JSON.stringify(
        { chars: 'qw', boxes: [0, 0, 40, 56, 40, 0, 80, 56], hit: 1, x: 75, y: 25 } as KeyTap));
      expect(tapOn(keys, 1, 150, 50, 2, letterSends(true))?.chars).assertEqual('qw;');
    });
    it('theNineKeysDigitsAndNoTapOnAnother', 0, () => {
      expect(tapOn(keys, 3, 250, 50, 2, /^[2-9]$/)?.chars).assertEqual('2');
      expect(tapOn(keys, 3, 250, 50, 2, letterSends(false))).assertUndefined();
      expect(tapOn(keys, 4, 330, 50, 2, letterSends(false))).assertUndefined();
    });
  });

  describe('KeyRules', () => {
    it('the_letters_are_drawn_on_the_keyboard_chosen_and_a_panel_on_its_own', 0, () => {
      expect(['PinyinNine', 'Shuangpin17', 'Pinyin14', 'Stroke', 'Text'].map((l: string) => shownBoard('Text', l)).join())
        .assertEqual('Nine,Luan17,Pinyin14,Stroke,Text');
      expect(strokeBy('action:stroke-any')).assertEqual('any');
      expect(strokeBy('action:paste')).assertUndefined();
      expect(typedOf('h', 'key', true).key).assertUndefined();
      expect(semicolonKey(SHUANGPIN, 'MS') && !semicolonKey(SHUANGPIN, 'Xiaohe') && !semicolonKey(PINYIN, 'MS')).assertTrue();
      expect(shownBoard('Symbol', 'PinyinNine')).assertEqual('Symbol');
    });

    it('the_emoji_searchs_letters_are_typed_and_not_written_on', 0, () => {
      expect(['Text', 'Nine', 'Luan17'].every(writtenOn)).assertTrue();
      expect(['EmojiSearch', 'Emoji', 'Symbol', 'Number', 'Stroke', 'EnglishNine'].some(writtenOn)).assertFalse();
      expect(['Pinyin14', 'Shuangpin18', 'ShuangpinNine', 'ZhuyinFull'].every(writtenOn)).assertTrue();
    });

    it('fen_ci_is_in_shifts_place_only_while_pinyin_is_typed', 0, () => {
      expect(separating(PINYIN, 'ni', false) && separating(SHUANGPIN, 'ni', false)).assertTrue();
      expect(separating(PINYIN, '', false)).assertFalse();
      expect(separating(ENGLISH, 'ni', false)).assertFalse();
      expect(separating(PINYIN, '土', true) || separating(SHUANGPIN, '土', true)).assertFalse();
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
      const up: Marks = { shortcuts: { 'full/a:up': { 'symbol': '!' }, 'full/a:down': { 'icon': 'x' } }, charShortcuts: true };
      expect(JSON.stringify(marksOfWays(up, true, false).shortcuts)).assertEqual('{"full/a:up":{"symbol":"!"},"full/a:down":{}}');
      expect(JSON.stringify(marksOfWays(up, false, true).shortcuts)).assertEqual('{"full/a:up":{},"full/a:down":{"icon":"x"}}');
      const own: Marks = { shortcuts: {}, firstUp: false, user: ['full/a:up'] };
      expect(JSON.stringify(marksOfWays(labelledMarks(own, false), true, true))).assertContain('"firstUp":false,"user":["full/a:up"]');
      expect(clockOf(new Date(2026, 11, 8, 9, 5, 7))).assertEqual(20261208090507);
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
