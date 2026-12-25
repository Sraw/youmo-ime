import { describe, expect, it } from '@ohos/hypium';
import type { FontTexts } from 'libyoumo_ohos.so';
import { FontGaps, FontGapsHost, FontGapsMemory } from '../main/ets/ime/FontGaps';

class Fonts {
  tested: string[] = [];
  told: string[] = [];
  turns: number = 0;

  host(prefs: FontGapsMemory, version: string, emoji: string[]): FontGapsHost {
    const asks: FontTexts = { emoji: emoji, text: ['℃', '𪚥'] };
    return {
      prefs: prefs, version: version,
      asks: () => asks,
      lacks: (lacking: FontTexts) => {
        this.told.push(`${lacking.emoji.join(',')}/${lacking.text.join(',')}`);
      },
      emoji: (all: string[]) => {
        this.tested.push(...all);
        return all.filter((e: string) => e !== '🫩');
      },
      text: async (all: string[]) => {
        this.tested.push(...all);
        return [1];
      },
      turn: async () => {
        this.turns++;
      }
    };
  }
}

export default function fontGapsTest() {
  describe('FontGaps', () => {
    // @Uat("TB-482")
    it('tests_each_once_for_a_system_and_keeps_what_is_lacking', 0, async () => {
      const prefs = new FontGapsMemory();
      const fonts = new Fonts();
      await FontGaps.tell(fonts.host(prefs, '6.0', ['😀', '🫩']));
      expect(fonts.told.join(' ')).assertEqual('🫩/𪚥');
      expect(fonts.tested.join(' ')).assertEqual('😀 🫩 ℃ 𪚥');
      expect(fonts.turns).assertEqual(2);
      await FontGaps.tell(fonts.host(prefs, '6.0', ['😀', '🫩']));
      expect(fonts.told.length).assertEqual(2);
      expect(fonts.told[1]).assertEqual('🫩/𪚥');
      expect(fonts.tested.length).assertEqual(4);
      await FontGaps.tell(fonts.host(prefs, '6.1', ['😀', '🫩']));
      expect(fonts.tested.length).assertEqual(8);
    });

    it('keeps_nothing_where_the_data_did_not_read', 0, async () => {
      const prefs = new FontGapsMemory();
      const fonts = new Fonts();
      await FontGaps.tell(fonts.host(prefs, '6.0', []));
      expect(fonts.told.length).assertEqual(0);
      expect(prefs.get('of')).assertEqual('');
    });
  });
}
