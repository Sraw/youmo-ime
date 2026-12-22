import { describe, expect, it } from '@ohos/hypium';
import { BAR_NAMES, BAR_PLACES, barChoice, barMovedSaid, barSteppedSaid, barWordsFit, barWouldSaid } from '../main/ets/common/BarButtons';

export default function barButtonsTest() {
  describe('BarButtons', () => {
    // @Uat("TB-372")
    it('the_menu_on_the_keyboard_names_each_place_and_what_is_full', 0, () => {
      expect(Array.from(BAR_PLACES.keys()).map((p: string) => barChoice(p, true)).join(' '))
        .assertEqual('放到左边 放到右边 展开后显示 从工具栏移除 隐藏');
      expect(barChoice('left', false)).assertEqual('放到左边（满了）');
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
    it('more_has_no_panel_to_go_to', 0, () => {
      expect(barWouldSaid([])).assertEqual('放在这里');
      expect(barWouldSaid(['clipboard'])).assertEqual('放在这里，剪贴板会挪到面板');
      expect(barWouldSaid(['more'])).assertEqual('放在这里，「更多」按钮放不下，会藏起来');
      expect(barMovedSaid('theme', 'toolbar', ['clipboard', 'more'])).assertEqual('主题放进展开栏了，剪贴板挪到了面板，「更多」按钮放不下，藏起来了');
      expect(barMovedSaid('more', 'left', [])).assertEqual('「更多」按钮在左边了');
    });

    // @Uat("TB-390")
    it('words_on_the_bar_are_whole_or_not_there', 0, () => {
      const slot = 36;
      const hint = 5 * 13;
      expect([1, 2, 3, 9].map((free: number) => barWordsFit(hint, free * slot)).join(' ')).assertEqual('false false true true');
      expect([1, 2, 3, 9].map((free: number) => barWordsFit(2 * hint, free * slot)).join(' ')).assertEqual('false false false true');
    });

    it('the_globe_has_a_name', 0, () => {
      expect(BAR_NAMES.get('globe')).assertEqual('切换输入法');
    });
  });
}
