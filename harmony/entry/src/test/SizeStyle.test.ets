import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { BottomPadding, CANDIDATE_SIZES, Edge, heightLevels, SIDE_LEVELS, SizeStyle } from '../main/ets/common/SizeStyle';

function read(values: Map<string, preferences.ValueType>): SizeStyle {
  return SizeStyle.from((key: string, fallback: preferences.ValueType) => values.get(key) ?? fallback);
}

function own(portrait: number, landscape: number, over: number, overLandscape: number): string {
  return `[["keyboard_bottom_padding_follow_theme",false],["keyboard_bottom_padding",${portrait}],["keyboard_bottom_padding_landscape",${landscape}],` +
    `["keyboard_bottom_flush",1],["keyboard_bottom_over",${over}],["keyboard_bottom_over_landscape",${overLandscape}]]`;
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

    it('工具栏占满编码行 is off till stored on', 0, () => {
      const on = (v: preferences.ValueType): boolean => read(new Map<string, preferences.ValueType>([['toolbar_fills_code_row', v]])).toolbarFills;
      expect(read(new Map<string, preferences.ValueType>()).toolbarFills || on('on') || on(false)).assertFalse();
      expect(on(true)).assertTrue();
    });

    it('候选栏最多显示几个词 is read as stored, one not offered as 自动', 0, () => {
      expect(read(new Map<string, preferences.ValueType>([['candidate_bar_count', 'Four']])).candidateBarCount).assertEqual('Four');
      expect(read(new Map<string, preferences.ValueType>()).candidateBarCount).assertEqual('Auto');
    });

    it('a level writes its numbers and stops following the theme; 跟随主题 writes the flag alone', 0, () => {
      expect(JSON.stringify(SIDE_LEVELS.puts(0))).assertEqual('[["keyboard_side_padding_follow_theme",true]]');
      const heights = heightLevels([[20, 34], [26, 42], [30, 49], [34, 55], [38, 60]]);
      expect(JSON.stringify(heights.puts(3)))
        .assertEqual('[["keyboard_height_follow_theme",false],["keyboard_height_percent",30],["keyboard_height_percent_landscape",49]]');
      expect(heights.names[2]).assertEqual('标准');
    });

    const steps = [[0, 0], [8, 4], [20, 12]];

    const told = [45, 0];

    it('自己调 picked or one slider moved leaves the way up not moved where it is', 0, () => {
      // 多 over the system's row: 45 upright, none turned
      const more = new BottomPadding(false, 2, steps, { from: [65, 12], kept: [65, 12], over: [20, 12] }, told);
      expect(`${more.names} ${more.at} ${more.from} ${more.lowest}`).assertEqual('跟随主题,自己调,以前选的：多 2 65,12 45,0');
      expect(JSON.stringify(more.puts(1))).assertEqual(own(65, 12, 20, 12));
      expect(JSON.stringify(more.moved(0, 80))).assertEqual(own(80, 12, -1, 12));
      expect(JSON.stringify(more.moved(1, 30))).assertEqual(own(65, 30, 20, -1));
      expect(more.moved(1, 12).length).assertEqual(0);
      expect(more.puts(2).length).assertEqual(0);
    });

    it('a 贴底 stored is 自己调 at its lowest, its numbers kept', 0, () => {
      const flush = new BottomPadding(false, -1, steps, { from: [45, 0], kept: [0, 0], over: [-1, -1] }, told);
      expect(`${flush.names} ${flush.at} ${flush.from}`).assertEqual('跟随主题,自己调 1 45,0');
      expect(JSON.stringify(flush.moved(1, 9))).assertEqual(own(0, 9, -1, -1));
    });

    it('a slider goes down to the edge where the system has not said how tall its row is', 0, () => {
      expect(`${new BottomPadding(true, -1, steps, { from: [45, 45], kept: [45, 45], over: [0, 0] }, [45, -1]).lowest}`).assertEqual('45,0');
    });

    it('跟随主题 leaves nothing of 底部边距 behind', 0, () => {
      const edge: Edge = { from: [80, 20], kept: [80, 20], over: [-1, -1] };
      expect(JSON.stringify(new BottomPadding(false, -2, steps, edge, told).puts(0)))
        .assertEqual('[["keyboard_bottom_padding_follow_theme",true],["keyboard_bottom_padding",0],["keyboard_bottom_padding_landscape",0],["keyboard_bottom_flush",0],["keyboard_bottom_over",-1],["keyboard_bottom_over_landscape",-1]]');
      expect(new BottomPadding(true, -2, steps, edge, told).at).assertEqual(0);
    });
  });
}
