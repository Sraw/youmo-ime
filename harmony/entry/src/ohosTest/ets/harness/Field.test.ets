import { describe, expect, it } from '@ohos/hypium';
import { ImeEvents } from '../../../main/ets/ime/ImeEvents';
import { EDIT_TELLS, IME_AWAY } from './ClientCases';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase } from './Strict';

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
