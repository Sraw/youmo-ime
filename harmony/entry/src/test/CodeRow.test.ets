import { describe, expect, it } from '@ohos/hypium';
import { CodeLine, CodeRow, CodeTap, inSight } from '../main/ets/ime/CodeRow';

// every letter 10 vp wide, 16 with the row grown
function lineOf(row: CodeRow, text: string, beside: boolean = false): CodeLine {
  return { text: text, wide: (t: string): number => t.length * (row.grown ? 16 : 10), beside: beside };
}

// laid out: as wide as the line and its sides, up to [most]
function lay(row: CodeRow, line: CodeLine, most: number): void {
  row.laid(Math.min(most, line.wide(line.text) + 8 + row.endPadding(line.beside)));
}

function said(at: CodeTap): string {
  return `${at.edge}${at.past ? ' past' : ''}`;
}

export default function codeRowTest() {
  describe('CodeRow', () => {
    // @Uat("PY-420")
    it('the_first_tap_on_the_small_row_is_on_the_letter_under_it', 0, () => {
      // [why, the line, syllables beside it, the most the row may be, the finger's x, what it is on]
      const rows: [string, string, boolean, number, number, string][] = [
        ['the first syllable', 'ni hao ma', false, 300, 20, '1'],
        ['the middle one', 'ni hao ma', false, 300, 59, '5'],
        ['the last one', 'ni hao ma', false, 300, 90, '8'],
        ['its last letter', 'ni hao ma', false, 300, 96, '9'],
        ['past the end', 'ni hao ma', false, 300, 99, '9 past'],
        ['syllables beside it', 'ni hao ma', true, 300, 59, '5'],
        ['a long code, its start cut off', 'ni hao ma ni hao ma', false, 106, 59, '15'],
        ['a long code past its end', 'ni hao ma ni hao ma', false, 106, 99, '19 past'],
        ['the whole width of the keyboard', 'ni hao ma', false, -1, 59, '5'],
        ['the whole width, past the end', 'ni hao ma', false, -1, 200, '9 past']
      ];
      const wrong = rows.map((r: [string, string, boolean, number, number, string]) => {
        const row = new CodeRow();
        const line = lineOf(row, r[1], r[2]);
        if (r[3] < 0) {
          row.laid(300);
        } else {
          lay(row, line, r[3]);
        }
        const got = said(row.touch(line, r[4]));
        return got === r[5] && row.grown ? '' : `${r[0]}: ${got}, grown ${row.grown}`;
      }).filter((w: string) => w.length > 0);
      expect(wrong.join('\n')).assertEqual('');
    });

    // @Uat("PY-420")
    it('a_tap_on_the_grown_row_is_on_the_letter_under_it', 0, () => {
      const row = new CodeRow();
      row.grown = true;
      const line = lineOf(row, 'ni hao ma');
      lay(row, line, 300);
      expect([20, 90, 151, 160].map((x: number) => said(row.touch(line, x))).join()).assertEqual('1,5,9,9 past');
      const long = lineOf(row, 'ni hao ma ni hao ma');
      lay(row, long, 200);
      // 144 of its 304 vp in sight, 48 past them
      expect([10, 150, 160].map((x: number) => said(row.touch(long, x))).join()).assertEqual('10,19,19 past');
    });

    // @Uat("PY-355")
    it('a_finger_held_is_read_once_the_grown_row_is_laid_out', 0, () => {
      const row = new CodeRow();
      const line = lineOf(row, 'ni hao ma');
      lay(row, line, 300);
      const seen: string[] = [`${row.settled()} ${row.touch(line, 59).edge}`];
      // the small row's width and the enlarged letters: the end, wherever the finger is
      seen.push(`${row.settled()} ${row.edgeAt(line, 59)}`);
      expect(row.moved(80)).assertFalse();
      expect(row.moved(59)).assertFalse();
      expect(row.laid(9 * 16 + 56)).assertEqual(59);
      expect(row.laid(9 * 16 + 56)).assertUndefined();
      expect(row.moved(80)).assertTrue();
      expect(row.laid(9 * 16 + 56)).assertUndefined();
      seen.push(`${row.settled()} ${row.edgeAt(line, 59)}`);
      row.grown = false;
      seen.push(`${row.settled()}`);
      expect(seen.join()).assertEqual('true 5,false 9,true 3,false');
    });

    // @Uat("PY-420")
    it('a_syllable_is_marked_where_it_is_drawn', 0, () => {
      const row = new CodeRow();
      const line = lineOf(row, 'ni h|ao ma');
      lay(row, line, 300);
      expect(row.box(line, 3, 7).join()).assertEqual('38,40');
      row.grown = true;
      lay(row, line, 300);
      expect(row.box(line, 3, 7).join()).assertEqual('56,64');
      // cut off at its start by 160 - 104
      lay(row, line, 160);
      expect(row.box(line, 3, 7).join()).assertEqual('8,56');
      expect(row.box(line, 0, 2).join()).assertEqual('8,1');
      expect([[0, 2], [3, 7], [8, 10]].map((at: number[]) => inSight(row.box(line, at[0], at[1]))).join()).assertEqual('false,true,true');
      expect(row.box(line, 8, 10).join()).assertEqual('80,32');
    });
  });
}
