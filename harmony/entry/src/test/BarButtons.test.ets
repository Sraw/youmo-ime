import { describe, expect, it } from '@ohos/hypium';
import type { BarPlace } from 'libyoumo_ohos.so';
import { BAR_NAMES, BAR_PLACES, barChoice, barDropRefused, barLit, barMovedSaid, barRefusedRow, barStateSaid, barSteppedSaid, barWantsTwo, barWithPins, barWordsFit, MORE_LIT, MORE_ROW, moreLit, moreRow } from '../main/ets/common/BarButtons';

export default function barButtonsTest() {
  describe('BarButtons', () => {
    // @Uat("TB-372")
    it('the_menu_on_the_keyboard_names_each_place_and_what_is_full', 0, () => {
      expect(Array.from(BAR_PLACES.keys()).map((p: string) => barChoice(p, true)).join(' '))
        .assertEqual('放到左边 放到右边 展开后显示 从工具栏移除 隐藏');
      expect(barChoice('left', false)).assertEqual('放到左边（满了）');
      expect(barChoice('toolbar', false, true)).assertEqual('展开后显示（要空出两格）');
    });

    // @Uat("TB-390")
    it('a_refused_drop_turns_its_row_red_and_says_how_many_slots_it_wants', 0, () => {
      const places = ['left', 'right', 'toolbar', 'panel', 'hidden'];
      const one: BarPlace[] = places.map((place: string): BarPlace => ({ place: place, fits: place !== 'toolbar', twoFree: place === 'toolbar' }));
      expect(places.map((p: string) => barWantsTwo(one, p)).join(' ')).assertEqual('false false true false false');
      expect(barDropRefused(barWantsTwo(one, 'toolbar'))).assertEqual('展开后放不下，要空出两格');
      expect(barDropRefused(barWantsTwo(one, 'left'))).assertEqual('两边满了，先拿一个下来');
      expect(['left', 'right', 'toolbar'].map((p: string) => barRefusedRow(p, true)).join(' ')).assertEqual('false false true');
      expect(['left', 'right', 'toolbar'].map((p: string) => barRefusedRow(p, false)).join(' ')).assertEqual('true true false');
    });

    // @Uat("TB-372")
    it('a_pin_away_for_now_keeps_its_slot', 0, () => {
      expect(barWithPins(['undo', 'emoji', 'more'], ['quick_input', 'emoji']).join(' ')).assertEqual('undo emoji more quick_input');
    });

    // @Uat("TB-392")
    it('what_a_move_did_is_said_with_whom_it_sent_to_the_panel', 0, () => {
      expect(barMovedSaid('clipboard', 'left', [])).assertEqual('剪贴板在左边了');
      expect(barMovedSaid('theme', 'toolbar', ['clipboard'])).assertEqual('主题放进展开栏了，剪贴板挪到了面板');
      expect(barMovedSaid('theme', 'toolbar', ['clipboard', 'globe'])).assertEqual('主题放进展开栏了，剪贴板、切换输入法挪到了面板');
      expect(barMovedSaid('theme', 'hidden', [])).assertEqual('主题藏起来了，在「工具栏按钮」设置里找回');
      expect(barMovedSaid('theme', 'hidden', [], true)).assertEqual('主题藏起来了');
      expect(barSteppedSaid('globe', false, [])).assertEqual('切换输入法往左挪了');
    });

    // @Uat("TB-394")
    it('more_is_a_button_like_the_others', 0, () => {
      expect(barMovedSaid('more', 'left', [])).assertEqual('「更多」按钮在左边了');
    });

    // @Uat("TB-390")
    it('words_on_the_bar_are_whole_or_not_there', 0, () => {
      const slot = 36;
      const hint = 5 * 13;
      expect([1, 2, 3, 9].map((free: number) => barWordsFit(hint, free * slot)).join(' ')).assertEqual('false false true true');
      expect([1, 2, 3, 9].map((free: number) => barWordsFit(2 * hint, free * slot)).join(' ')).assertEqual('false false false true');
    });

    // @Uat("TB-452")
    it('a_switch_is_said_with_its_state', 0, () => {
      expect([true, false].map((on: boolean) => barStateSaid('单手模式', on)).join(' ')).assertEqual('单手模式，已开 单手模式，已关');
    });

    // @Uat("TB-452")
    it('the_bar_does_not_light_the_engines_toggles', 0, () => {
      expect(['trad_simp', 'full_width', 'punctuation', 'one_handed'].map((k: string) => barLit(k, true)).join(' ')).assertEqual('false false false true');
      expect(barLit('one_handed', false)).assertFalse();
    });

    // @Uat("TB-485")
    it('mores_rows_are_lower_where_that_shows_all_of_them_and_else_as_ever', 0, () => {
      const line = 16.8;
      // twelve in the usual keys, thirteen, seventeen, thirteen in low keys and on its side
      expect([[244, 12], [244, 13], [244, 17], [180, 13], [189, 13], [189, 12], [189, 8]].map((c: number[]) => moreRow(c[0], c[1], line)).join(' '))
        .assertEqual(`72 61 72 72 72 63 72`);
      // a larger text's name needs more room
      expect(moreRow(244, 13, 30)).assertEqual(MORE_ROW);
      expect([72, 61, 55].map((row: number) => moreLit(row, line)).join(' ')).assertEqual(`${MORE_LIT} ${MORE_LIT} 30`);
    });

    it('the_globe_has_a_name', 0, () => {
      expect(BAR_NAMES.get('globe')).assertEqual('切换输入法');
    });
  });
}
