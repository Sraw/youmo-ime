import { describe, expect, it } from '@ohos/hypium';
import { ImeEvents } from '../../../main/ets/ime/ImeEvents';
import { EDIT_TELLS, IME_AWAY } from './ClientCases';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase } from './Strict';
import { TOOLBAR } from '../../../main/ets/ime/Toolbar';

export default function fieldHarnessTest() {
  describe('FieldHarness', () => {
    // the calls and what is told back as measured on the emulator: 你好 inserted, the cursor told at 2; ⌫ deletes
    // forward (toward the start), the cursor told at 1
    it('clientSmoke', 0, async () => harnessCase('FieldHarness/clientSmoke', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      field.calls.splice(0, field.calls.length);
      h.type('nihao');
      h.tap('space');
      const inserted = field.calls.filter((c: string) => !c.startsWith('preview') && c !== 'finishPreview').join();
      const told = field.told.length;
      h.settle();
      h.tap('backspace');
      const deleted = field.calls.slice(-1).join();
      const toldDelete = field.told.map((at: number[]) => at.join(' ')).join();
      h.settle();
      const text = field.text;
      h.close();
      expect(inserted).assertEqual('insert 你好');
      expect(told).assertEqual(EDIT_TELLS);
      expect(deleted).assertEqual('deleteForward 1');
      expect(toldDelete).assertEqual('1 1');
      expect(text).assertEqual('你');
    }));
    // ⌫ back to a sum offers it again, as a digit typed would; with the cursor mid-number (10*2|5) the sum before it is
    // not the one written: nothing
    it('aSumOfferedAfterBackspaceNotMidNumber', 0, async () => harnessCase('FieldHarness/aSumOfferedAfterBackspaceNotMidNumber', async () => {
      const field = new FakeField();
      field.text = '3+3 ';
      field.start = field.end = 4;
      const h = await KeyboardHarness.typing(field);
      h.tap('backspace');
      h.settle();
      // the sum's length offered: what the bar shows is decided as it is drawn, which the harness does not
      const again = TOOLBAR.fold.sumLength();
      const next = new FakeField();
      next.text = '10*2 5';
      next.start = next.end = 5;
      h.switchField(next);
      h.tap('backspace');
      h.settle();
      const mid = TOOLBAR.fold.sumLength();
      const text = next.text;
      h.close();
      expect(again).assertEqual(3);
      expect(text).assertEqual('10*25');
      expect(mid).assertEqual(0);
    }));
    // ClientCases' measured order: another input method switched to (inputStop), ours again (nothing), then a field
    // focused: the keyboard types into it as into a new process's
    it('awayAndBackTypesInTheNextField', 0, async () => harnessCase('FieldHarness/awayAndBackTypesInTheNextField', async () => {
      const first = new FakeField();
      const h = await KeyboardHarness.typing(first);
      h.type('ni');
      IME_AWAY.forEach(() => ImeEvents.inputStop());
      h.settle();
      const next = new FakeField();
      h.switchField(next);
      h.type('nihao');
      h.tap('space');
      h.settle();
      const texts = `${first.text}|${next.text}`;
      h.close();
      expect(texts).assertEqual('|你好');
    }));
    // another field focused mid-word: what was typed is not carried into it
    it('switchFieldMidWord', 0, async () => harnessCase('FieldHarness/switchFieldMidWord', async () => {
      const first = new FakeField();
      const h = await KeyboardHarness.typing(first);
      h.type('ni');
      const next = new FakeField();
      h.switchField(next);
      h.type('women');
      h.tap('space');
      h.settle();
      const texts = `${first.text}|${next.text}`;
      h.close();
      expect(texts).assertEqual('|我们');
    }));
  });
}
