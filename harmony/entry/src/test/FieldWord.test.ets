import { describe, expect, it } from '@ohos/hypium';
import { applied, beforeCommand, beforeGlide, beforeMove, dropTyped, fieldAmong, FieldRead, GestureDoors, mayChange, typedText, withCursor } from '../main/ets/ime/FieldWord';

// what a gesture asks for, in order
function asked(english: boolean, composing: boolean, sure: boolean, f: (d: GestureDoors) => void): string {
  const calls: string[] = [];
  f({
    english: () => english,
    composing: () => composing,
    read: () => {
      calls.push('read');
      const read: FieldRead = { before: 'helli', cursor: 5 };
      return read;
    },
    sure: () => sure,
    commitFirst: () => {
      calls.push('commit');
    },
    takeWord: (r: FieldRead) => {
      calls.push(`take ${r.before}`);
    },
    clear: () => {
      calls.push('clear');
    },
    forget: () => {
      calls.push('forget');
    }
  });
  return calls.join();
}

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
      expect(mayChange(String.fromCodePoint(0xF0044), true)).assertFalse();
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

    it('whatIsTypedGoesInBeforeACommand', 0, () => {
      expect(asked(false, true, true, beforeCommand)).assertEqual('commit,clear');
      expect(asked(false, false, true, beforeCommand)).assertEqual('clear');
    });

    it('englishWordStaysAsTheCursorMoves', 0, () => {
      const moves = (english: boolean, composing: boolean): string => {
        let goes = false;
        const calls = asked(english, composing, true, (d: GestureDoors) => {
          goes = beforeMove(d);
        });
        return `${goes} ${calls}`;
      };
      expect(moves(true, true)).assertEqual('true clear');
      expect(moves(false, true)).assertEqual('false ');
      expect(moves(false, false)).assertEqual('true ');
    });

    it('aGlideAfterAWordNotSureForgetsIt', 0, () => {
      const glide = (d: GestureDoors): void => {
        beforeGlide(d);
      };
      expect(asked(true, true, false, glide)).assertEqual('read,forget');
      expect(asked(true, true, true, glide)).assertEqual('read');
      expect(asked(false, true, false, glide)).assertEqual('');
    });

    it('cursorShownInsideWhatIsTyped', 0, () => {
      expect(withCursor('ni hao', 6)).assertEqual('ni hao');
      expect(withCursor('ni hao', 2)).assertEqual('ni| hao');
      expect(withCursor('', 0)).assertEqual('');
    });

    it('englishDroppedLeavesTheFieldToo', 0, () => {
      expect(asked(true, true, true, dropTyped)).assertEqual('read,take helli,clear');
      expect(asked(false, true, true, dropTyped)).assertEqual('clear');
    });
  });
}
