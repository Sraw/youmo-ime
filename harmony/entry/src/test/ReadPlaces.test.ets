import { describe, expect, it } from '@ohos/hypium';
import { ReadPlace, readPlaces } from '../main/ets/ime/ReadPlaces';

export default function readPlacesTest() {
  describe('ReadPlaces', () => {
    it('a_screen_reader_finds_each_syllable_and_the_whole_input_apart', 0, () => {
      // [why, the syllables' boxes, the row's width, grown, the last letter's middle, each place's left, width and syllable]
      const rows: [string, number[][], number, boolean, number | undefined, string][] = [
        ['not grown: as drawn, no whole input', [[8, 20], [30, 30]], 200, false, undefined, '8,20,0 30,30,1'],
        ['the whole input past the end', [[8, 20], [30, 30]], 200, true, undefined, '8,20,0 30,30,1 152,48,-1'],
        ['a code up to the end', [[8, 20], [100, 70]], 200, true, undefined, '8,20,0 100,52,1 152,48,-1'],
        ['syllables beside: the last letter\'s right half', [[8, 20], [30, 30]], 60, true, 55, '8,20,0 30,25,1 55,5,-1'],
        ['the last syllable one letter', [[8, 20], [30, 10]], 40, true, 35, '8,20,0 30,5,1 35,5,-1'],
        ['the code cut at its start', [[0, 1], [0, 40]], 40, true, 35, '0,1,0 0,35,1 35,5,-1'],
        ['no room left of it or in it', [[40, 10]], 30, true, 35, '40,1,0 35,1,-1'],
        ['a row narrower than what is kept past the code', [[8, 20]], 30, true, undefined, '8,1,0 0,30,-1']
      ];
      const wrong = rows.map((r: [string, number[][], number, boolean, number | undefined, string]) => {
        const places = readPlaces(r[1], r[1].map(() => 'a'), r[2], r[3], r[4]);
        const got = places.map((p: ReadPlace) => `${p.left},${p.wide},${p.syllable}`).join(' ');
        return got === r[5] ? '' : `${r[0]}: ${got}`;
      }).filter((w: string) => w.length > 0);
      expect(wrong.join('\n')).assertEqual('');
      expect(readPlaces([[8, 20], [30, 30]], ['ni', 'hao'], 200, true).map((p: ReadPlace) => p.said).join())
        .assertEqual('ni，第 1 个音节，共 2 个,hao，第 2 个音节，共 2 个,整句');
    });
  });
}
