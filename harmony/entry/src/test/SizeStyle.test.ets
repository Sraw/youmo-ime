import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { BOTTOM_LEVELS, CANDIDATE_SIZES, heightLevels, SIDE_LEVELS, SizeStyle } from '../main/ets/common/SizeStyle';

function read(values: Map<string, preferences.ValueType>): SizeStyle {
  return SizeStyle.from((key: string, fallback: preferences.ValueType) => values.get(key) ?? fallback);
}

export default function sizeStyleTest() {
  describe('SizeStyle', () => {
    it('reads Android\'s defaults where nothing or nothing of its kind is stored', 0, () => {
      const s = read(new Map<string, preferences.ValueType>([['keyboard_height_percent', 'tall'], ['key_radius_choice', 'Oval'],
        ['candidate_text_size', 40], ['code_row_style', 'InField']]));
      expect(`${s.heightFollow} ${s.height} ${s.sideFollow} ${s.side} ${s.bottomFollow} ${s.bottom}`)
        .assertEqual('true 30,49 true 0,0 true 0,0,0');
      expect(`${s.codeRow} ${s.candidateTextSp} ${s.candidateFirstBlock} ${s.keyBorder} ${s.keyRadius}`)
        .assertEqual('InField 28 false FollowTheme FollowTheme');
      expect(CANDIDATE_SIZES.length).assertEqual(15);
      expect(read(new Map<string, preferences.ValueType>([['candidate_bar_count', 'Nine']])).candidateBarCount).assertEqual('Auto');
    });

    it('候选栏最多显示几个词 is read as stored, one not offered as 自动', 0, () => {
      expect(read(new Map<string, preferences.ValueType>([['candidate_bar_count', 'Four']])).candidateBarCount).assertEqual('Four');
      expect(read(new Map<string, preferences.ValueType>()).candidateBarCount).assertEqual('Auto');
    });

    it('a level writes its numbers and stops following the theme; 跟随主题 writes the flag alone', 0, () => {
      expect(JSON.stringify(BOTTOM_LEVELS.puts(1)))
        .assertEqual('[["keyboard_bottom_padding_follow_theme",false],["keyboard_bottom_padding",0],["keyboard_bottom_padding_landscape",0],["keyboard_bottom_flush",1]]');
      expect(JSON.stringify(SIDE_LEVELS.puts(0))).assertEqual('[["keyboard_side_padding_follow_theme",true]]');
      const heights = heightLevels([[20, 34], [26, 42], [30, 49], [34, 55], [38, 60]]);
      expect(JSON.stringify(heights.puts(3)))
        .assertEqual('[["keyboard_height_follow_theme",false],["keyboard_height_percent",30],["keyboard_height_percent_landscape",49]]');
      expect(heights.names[2]).assertEqual('标准');
    });
  });
}
