import { describe, expect, it } from '@ohos/hypium';
import type { KeyTap } from 'libyoumo_ohos.so';
import { acts, cellSaid, clockOf, extraKey, keypadBy, listShown, returnFace, semicolonKey, separating, shownBoard, strokeBy, strokeLetters, strokesTyped, swipedBy, tapOn, typedBy, typedOf, TypingKey, letterSends, writtenOn } from '../main/ets/ime/KeyRules';
import { ENGLISH, PINYIN, SHUANGPIN } from '../main/ets/common/InputMethods';
import { keyMenu } from '../main/ets/ime/KeyPopups';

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
    it('aStackedKeysMarkIsNoKeyOfItsOwn', 0, () => {
      const stacked = ['a|', '', 'b'].map((send: string, i: number) => ({ send: send, left: i, top: 0, right: i + 1, bottom: 1 } as TypingKey));
      const tap = tapOn(stacked, 2, 2, 0, 1, /^.\|?$/);
      expect(tap?.chars).assertEqual('a|b');
      expect(tap?.hit).assertEqual(1);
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
      expect(semicolonKey(SHUANGPIN, true) && !semicolonKey(SHUANGPIN, false) && !semicolonKey(PINYIN, true)).assertTrue();
      expect(shownBoard('Symbol', 'PinyinNine')).assertEqual('Symbol');
    });

    it('the_emoji_searchs_letters_are_typed_and_not_written_on', 0, () => {
      expect(['Text', 'Nine', 'Luan17'].every(writtenOn)).assertTrue();
      expect(['EmojiSearch', 'Emoji', 'Symbol', 'Number', 'EnglishNine'].some(writtenOn)).assertFalse();
      expect(['Pinyin14', 'Shuangpin18', 'ShuangpinNine', 'ZhuyinFull', 'Stroke'].every(writtenOn)).assertTrue();
    });

    it('the_stroke_boards_nine_keys_are_letters_only_while_written_on', 0, () => {
      const nine = [1, 2, 3, 4, 5, 6, 7, 8, 9].map((n: number) => `stroke/${n}`);
      expect(nine.every((k: string) => strokeLetters(k, true).length > 0)).assertTrue();
      expect(nine.some((k: string) => strokeLetters(k, false).length > 0)).assertFalse();
      // 0, 重输, ⌫ and the column stay keys
      expect(['stroke/0', 'retype', 'backspace', 'space', undefined].some((k) => strokeLetters(k, true).length > 0)).assertFalse();
    });

    it('fen_ci_is_in_shifts_place_only_while_pinyin_is_typed', 0, () => {
      expect(separating(PINYIN, 'ni', false) && separating(SHUANGPIN, 'ni', false)).assertTrue();
      expect(separating(PINYIN, '', false)).assertFalse();
      expect(separating(ENGLISH, 'ni', false)).assertFalse();
      expect(separating(PINYIN, '土', true) || separating(SHUANGPIN, '土', true)).assertFalse();
    });

    it('the_stroke_boards_wildcard_and_split_show_for_strokes_typed_not_for_what_is_written', 0, () => {
      expect(strokesTyped('一丿', false)).assertTrue();
      expect(strokesTyped('一', true)).assertFalse();
      expect(strokesTyped('', false)).assertFalse();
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

    it('a_tables_extra_key_is_one_the_face_has_nowhere_else', 0, () => {
      expect(extraKey('*', ['*', '@'], false)).assertUndefined();
      expect(extraKey('*', ['*', '@'], true)).assertEqual('star');
      expect(extraKey('/;,.', ['*'], false)).assertEqual('semicolon');
      expect(extraKey('', [], true)).assertUndefined();
      expect(typedBy('code:U+F0104')?.key?.codePointAt(0)).assertEqual(0xF0104);
      expect(typedBy('code:U+F0104')?.plain).assertEqual('');
    });

    it('a_clock_is_the_local_time_in_digits', 0, () => {
      expect(clockOf(new Date(2026, 11, 8, 9, 5, 7))).assertEqual(20261208090507);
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
  describe('keyMenu', () => {
    it('returns_menu_is_newline_under_the_finger_then_emoji', 0, () => {
      const menu = keyMenu(['newline', 'picker:', 'lookup']);
      expect(menu.items.join(',')).assertEqual('换行,表情');
      expect(menu.commits.join(',')).assertEqual('command:newline,command:emoji');
    });
  });
  describe('cellSaid', () => {
    it('a_keys_letter_on_the_column_is_said_apart_from_the_syllable', 0, () => {
      const said = ['a', '字母 A'];
      expect(cellSaid('syllable', 'A', said, 1)).assertEqual('字母 A');
      expect(cellSaid('syllable', 'a', said, 0)).assertEqual('a');
      // none said: as shown; a mark's cell as shown
      expect(cellSaid('syllable', 'ni', [], 0)).assertEqual('ni');
      expect(cellSaid('commit', '，', said, 1)).assertEqual('，');
    });
  });
}
