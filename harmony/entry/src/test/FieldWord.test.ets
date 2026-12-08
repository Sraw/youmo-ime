import { describe, expect, it } from '@ohos/hypium';
import { applied, fieldAmong, mayChange, typedText } from '../main/ets/ime/FieldWord';

function forgets(made: boolean, holds: boolean): boolean {
  let forgot = false;
  const ok = applied({
    make: () => made,
    holds: () => holds,
    forget: () => {
      forgot = true;
    }
  });
  return forgot && !ok;
}

export default function fieldWordTest() {
  describe('FieldWord', () => {
    it('aWriteThatBrokeOffOrWasNotMadeIsForgotten', 0, () => {
      expect(forgets(false, true) && forgets(true, false)).assertTrue();
      expect(forgets(true, true)).assertFalse();
    });
    it('aLetterOrBackspaceInTheWordChangesNothingPutIn', 0, () => {
      expect(mayChange('a', false) || mayChange('T', true) || mayChange('backspace', true)).assertFalse();
      expect(mayChange('backspace', false) && mayChange('space', true) && mayChange(',', false)).assertTrue();
      expect(["'", '-'].some((n) => mayChange(n, true)) || mayChange('pageUp', true) || mayChange('pageDown', false)).assertFalse();
      expect(["'", '-'].every((n) => mayChange(n, false))).assertTrue();
    });
    it('aKeyTypesItselfButNoCode', 0, () => {
      expect(['space', ',', 'backspace', 'pageUp', 'enter', String.fromCodePoint(0xF0104)].map((n) => typedText(n)).join('|'))
        .assertEqual(' |,|backspace|||');
    });
    it('attributesThatDoNotReadAreAPasswords', 0, () => {
      expect(fieldAmong(undefined, [7]) && fieldAmong(7, [7])).assertTrue();
      expect(fieldAmong(0, [7])).assertFalse();
    });
  });
}
