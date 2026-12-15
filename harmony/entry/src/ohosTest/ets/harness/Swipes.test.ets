import { describe, expect, it } from '@ohos/hypium';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase } from './Strict';
import { Typing } from '../../../main/ets/ime/Typing';
import { swipeGuardHintDue } from '../../../main/ets/ime/SwipeGuardHint';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { preferences } from '@kit.ArkData';

function typed(h: KeyboardHarness, words: string): void {
  for (const w of words.split(' ')) {
    h.type(w);
    h.tap('space');
    h.settle();
  }
}

export default function swipesHarnessTest() {
  describe('SwipesHarness', () => {
    // the guard's notice the first three times on this device, then no more (KB-350's count)
    it('theGuardsNoticeIsSaidThreeTimes', 0, async () => harnessCase('SwipesHarness/theGuardsNoticeIsSaidThreeTimes',
      async () => {
        // the application's context: preferences take the test HAP's own as invalid
        const context = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().getApplicationContext();
        const kept = preferences.getPreferencesSync(context, { name: 'swipe_guard' });
        kept.clearSync();
        const due = [1, 2, 3, 4].map(() => swipeGuardHintDue(context));
        kept.clearSync();
        await kept.flush();
        expect(due.join(',')).assertEqual('true,true,true,false');
      }));
    // @Uat("KB-146")
    // @From 31d8e44ac:uat/scripts/02-keyboard.py kb146
    it('spaceSlideMovesTheCursorAndSelects', 0, async () => harnessCase('SwipesHarness/spaceSlideMovesTheCursorAndSelects',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        typed(h, 'nihao women');
        h.swipe('space', -1.5);
        typed(h, 'zhong');
        const t = field.text;
        h.swipe('space', 4);
        h.swipe('space', -4, -6);
        typed(h, 'hao');
        const left = field.text;
        h.close();
        expect(t.replace('中', '') === '你好我们' && !t.endsWith('中') && !t.includes(' ')).assertTrue();
        expect(left).assertEqual('好');
      }));
    // @Uat("KB-147")
    // @From 31d8e44ac:uat/scripts/02-keyboard.py kb147
    it('backspaceTapSlideAndHold', 0, async () => harnessCase('SwipesHarness/backspaceTapSlideAndHold', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      typed(h, 'nihao women');
      h.tap('backspace');
      h.settle();
      const one = field.text;
      h.swipe('backspace', -1);
      const some = field.text;
      h.type('nihao');
      const before = h.preedit().replace(/[ ']/g, '');
      h.swipe('backspace', -1);
      const typing = `${field.text}|${h.preedit()}`;
      typed(h, 'nihao women');
      h.hold('backspace', 1200);
      const held = field.text;
      h.close();
      expect(one).assertEqual('你好我');
      expect(some.length < 2 && one.startsWith(some)).assertTrue();
      expect(before).assertEqual('nihao');
      expect(typing).assertEqual(`${some}|`);
      expect(held).assertEqual('');
    }));
    // @Uat("KB-150")
    // @From 31d8e44ac:uat/scripts/02-keyboard.py kb150
    it('backspaceUpClearsDownRestores', 0, async () => harnessCase('SwipesHarness/backspaceUpClearsDownRestores',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        typed(h, 'nihao women');
        h.swipe('backspace', 0, -1.5);
        const cleared = field.text;
        const said = Typing.shown.said;
        h.swipe('backspace', 0, 1.5);
        const restored = field.text;
        h.tap('backspace');
        h.settle();
        h.tap('backspace');
        h.settle();
        const two = field.text;
        h.swipe('backspace', 0, 1.5);
        const again = field.text;
        h.type('zhong');
        const zhong = h.preedit().replace(/ /g, '');
        h.swipe('backspace', 0, -1.5);
        const upTyping = `${field.text}|${h.preedit()}`;
        h.swipe('backspace', 0, 1.5);
        const back = `${field.text}|${h.preedit().replace(/ /g, '')}`;
        h.close();
        expect(cleared).assertEqual('');
        expect(said).assertEqual('已清除');
        expect(restored).assertEqual('你好我们');
        expect(two).assertEqual('你好');
        expect(again).assertEqual('你好我们');
        expect(zhong).assertEqual('zhong');
        expect(upTyping).assertEqual('你好我们|');
        expect(back).assertEqual('你好我们|zhong');
      }));
    // @Uat("KB-151")
    // @From 31d8e44ac:uat/scripts/02-keyboard.py kb151
    it('spaceSlideMovesInThePreedit', 0, async () => harnessCase('SwipesHarness/spaceSlideMovesInThePreedit', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      h.type('niao');
      h.swipe('space', -0.8);
      const p = h.preedit();
      h.swipe('space', -4);
      h.swipe('space', 4);
      const after = `${h.preedit().replace(/ /g, '')}|${field.text}`;
      h.close();
      expect(p.includes('|') && p.replace(/[| ]/g, '') === 'niao').assertTrue();
      expect(after).assertEqual('niao|');
    }));
  });
}
