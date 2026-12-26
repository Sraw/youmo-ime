import { beforeAll, describe, expect, it } from '@ohos/hypium';
import type { SwipeCommandGroup, SwipeSlotData, SwipeStored } from 'libyoumo_ohos.so';
import { addedSaid, FatesOf, capRowHeight, fateNote, fateSaid, gestureSaid, layoutTabsOf, slotSummary, storedIn, storedOf, swipeWrites, tabOfCommand, titleOf, variablesSaid, waysSaid } from '../main/ets/common/KeySwipes';
import { commandGroupName, commandMark, nameCommands } from '../main/ets/common/CommandNames';
import { SHUANGPIN, STROKE, PINYIN } from '../main/ets/common/InputMethods';
import { LayoutEntry } from '../main/ets/common/Layouts';
import { Settings } from '../main/ets/common/Settings';

function stored(): SwipeStored {
  return { swipes: '', lists: undefined, up: true, down: true, upAt: 'TopRight', downAt: 'TopLeft', scroll: '', pet: '' };
}

function fates(label: string, upright: string | undefined, turned: string | undefined): FatesOf {
  const of = (f: string | undefined): Map<string, Map<boolean, string>> => {
    const m: Map<string, Map<boolean, string>> = new Map([['full/a', new Map<boolean, string>([[false, 'set']])]]);
    if (f !== undefined) {
      m.set('full/j', new Map<boolean, string>([[false, f]]));
    }
    return m;
  };
  return { label: label, upright: of(upright), turned: of(turned) };
}

function slot(kind: string, text: string, command: string): SwipeSlotData {
  return { kind: kind, text: text, variables: false, label: '', command: command, asText: false, key: '' };
}

export default function keySwipesTest() {
  describe('KeySwipes', () => {
    // the library, whose table it is, does not load here
    beforeAll(() => {
      nameCommands({
        commands: [
          { key: 'panel', name: '打开 ⋯ 面板', mark: '面板' }, { key: 'toolbar', name: '展开/收起工具栏', mark: '工具' },
          { key: 'undo', name: '撤销', mark: '撤销' }, { key: 'select_all', name: '全选', mark: '全选' },
          { key: 'copy', name: '复制', mark: '复制' }
        ],
        groups: [{ key: 'cursor', name: '光标', mark: '' }, { key: 'keyboard', name: '键盘', mark: '' }]
      });
    });

    it('names the commands\' tabs by the keys the engine gives them', 0, () => {
      expect(commandGroupName('cursor')).assertEqual('光标');
      expect(commandGroupName('keyboard')).assertEqual('键盘');
      // one a later engine adds is shown by its key, not left out
      expect(commandGroupName('later')).assertEqual('later');
      expect(commandMark('toolbar')).assertEqual('工具');
      expect(commandMark('later')).assertEqual('');
    });

    it('opens the commands on the chosen one\'s tab', 0, () => {
      const groups: SwipeCommandGroup[] = [{ group: 'edit', commands: ['copy'] }, { group: 'stroke', commands: ['tone_1', 'tone_4'] }];
      expect(tabOfCommand(groups, 'tone_4')).assertEqual(1);
      expect(tabOfCommand(groups, 'copy')).assertEqual(0);
      expect(tabOfCommand(groups, 'none')).assertEqual(-1);
    });

    it('says a gesture\'s command, one this keyboard does not do, and one of a later version', 0, () => {
      const offered = ['none', 'panel', 'toolbar'];
      expect(gestureSaid('none', offered)).assertEqual('无');
      expect(gestureSaid('panel', offered)).assertEqual('打开 ⋯ 面板');
      expect(gestureSaid('toolbar', offered)).assertEqual('展开/收起工具栏');
      // another platform's, in a backup restored here
      expect(gestureSaid('undo', offered)).assertEqual('撤销（鸿蒙上用不了）');
      expect(gestureSaid('later', offered)).assertEqual('新版本的命令');
    });

    it('writes only what an action changed, and an undone key_lists as removed', 0, () => {
      const was = stored();
      const now = stored();
      now.up = false;
      now.upAt = 'TopLeft';
      now.downAt = 'TopRight';
      now.lists = '@2';
      const w = swipeWrites(was, now);
      expect(JSON.stringify(w.puts))
        .assertEqual('[["key_lists","@2"],["swipe_up",false],["swipe_up_position","TopLeft"],["swipe_down_position","TopRight"]]');
      expect(w.removes.length).assertEqual(0);
      const back = swipeWrites(now, stored());
      expect(JSON.stringify(back.removes)).assertEqual('["key_lists"]');
      expect(swipeWrites(was, stored()).puts.length).assertEqual(0);
    });

    it('says why what was typed was not added', 0, () => {
      expect(addedSaid({ code: '', long: '', full: false }, false, 16)).assertEqual('');
      expect(addedSaid({ code: 'U+F8C1', long: '', full: false }, false, 16)).assertEqual('U+F8C1 是键盘内部用的按键码，不能设成按键字符。');
      expect(addedSaid({ code: '', long: 'zhangsan1990@gmail.com', full: false }, false, 16))
        .assertEqual('每项最多 16 个字，没有加上；长的请用滑动的文字。');
      expect(addedSaid({ code: '', long: '', full: true }, true, 24)).assertEqual('一列最多 24 项，多出的没有加上。');
      expect(addedSaid({ code: '', long: '', full: true }, false, 16)).assertEqual('一个键最多 16 个字符，多出的没有加上。');
    });

    it('puts what its door holds back into the settings, but the sideways ways', 0, () => {
      const now: SwipeStored = { swipes: '@1\tfirst-up', lists: '@2', up: false, down: true, upAt: 'TopLeft', downAt: 'TopRight',
        scroll: '@1', pet: '@1;tap=copy', left: true, right: true };
      const s = new Settings();
      storedIn(s, now);
      expect(JSON.stringify(swipeWrites(now, storedOf(s)))).assertEqual('{"puts":[],"removes":[]}');
      expect(s.swipeLeft || s.swipeRight).assertFalse();
      now.lists = undefined;
      storedIn(s, now);
      expect(s.keyLists).assertUndefined();
    });

    it('gives 乱序17 a tab while 双拼 types on it, 笔画 while added, and each drawn layout once', 0, () => {
      const text = (path: string): string => path;
      const mine = new LayoutEntry('mine', '<layout/>', undefined);
      const tabs = layoutTabsOf('Luan17', [PINYIN, SHUANGPIN, STROKE], [mine, undefined, mine], text);
      expect(JSON.stringify(tabs.map((t) => [t.id, t.name, t.text, t.user]))).assertEqual(
        '[["luan17","乱序17","scene/luan17.xml",false],["stroke","笔画","scene/stroke.xml",false],["mine","mine","<layout/>",true]]');
      expect(layoutTabsOf('Luan17', [PINYIN], [], text).length).assertEqual(0);
      expect(layoutTabsOf('Xiaohe', [SHUANGPIN], [], text).length).assertEqual(0);
      expect(titleOf({ form: 'layout:mine', title: '我的', rows: [], leftAligned: false, edited: 0, letters: false }, 'layout:mine'))
        .assertEqual('我的');
      expect(titleOf(undefined, 't9')).assertEqual('九键');
    });

    it('tells a way drawn otherwise as SwipeFates.note does', 0, () => {
      expect(fateSaid('set', undefined)).assertUndefined();
      expect(fateSaid('short:复…', 'short:复…')).assertEqual('画不下，键上显示为「复…」');
      expect(fateSaid('sign', 'sign')).assertEqual('画不下，键上显示为图标');
      expect(fateSaid('dropped', 'dropped')).assertEqual('画不下，键上不显示（滑动照常有效）');
      expect(fateSaid('sign', 'set')).assertEqual('竖拿显示为图标，横拿照常显示');
      expect(fateSaid(undefined, 'dropped')).assertEqual('竖拿照常显示，横拿不显示（滑动照常有效）');
    });

    it('says what a text with variables types now and what is not filled in, as TextVariableHelp', 0, () => {
      expect(JSON.stringify(variablesSaid({ now: '', problems: [] }))).assertEqual('["现在什么也打不出"]');
      expect(JSON.stringify(variablesSaid({ now: '2026年 5$', problems: [{ written: '$yaer', dropped: true },
        { written: '$', dropped: false }] }))).assertEqual(
        '["现在打出：2026年 5$","不认识 $yaer，会被去掉；要打出 $ 就写 $$","$ 会原样打出；要打出 $ 就写 $$"]');
    });

    it('says a key\'s ways and a slot as Android\'s cards do', 0, () => {
      expect(waysSaid(slot('command', '', 'select_all'), slot('first', '', ''))).assertEqual('上滑 全选，下滑 长按首选');
      expect(waysSaid(slot('empty', '', ''), slot('text', 'uat', ''))).assertEqual('下滑 uat');
      expect(waysSaid(slot('empty', '', ''), slot('first', '', ''), slot('text', '左', ''), slot('empty', '', '')))
        .assertEqual('下滑 长按首选，左滑 左');
      expect(slotSummary(slot('first', '', ''), '1')).assertEqual('长按首选 1');
      const labelled = slot('command', '', 'copy');
      labelled.asText = true;
      expect(slotSummary(labelled, undefined)).assertEqual('命令：复制（显示成文字）');
      labelled.label = 'Cp';
      expect(slotSummary(labelled, undefined)).assertEqual('命令：复制（显示为「Cp」）');
      expect(slotSummary(slot('empty', '', ''), undefined)).assertEqual('空');
    });

    it('tells the worst of every keyboard the input methods show, by name where they differ (SwipeFates.note)', 0, () => {
      expect(fateNote([fates('全键盘', 'sign', 'set'), fates('九键', 'set', 'set')], 'full/j', false))
        .assertEqual('全键盘：竖拿显示为图标，横拿照常显示');
      expect(fateNote([fates('全键盘（拼音）', 'sign', 'sign'), fates('全键盘（英文）', 'sign', 'sign')], 'full/j', false))
        .assertEqual('画不下，键上显示为图标');
      expect(fateNote([fates('全键盘', 'short:现…', 'set'), fates('乱序17', 'dropped', 'sign')], 'full/j', false))
        .assertEqual('乱序17：竖拿不显示（滑动照常有效），横拿显示为图标');
      // as set, no fate for the way, a scene not made: nothing said
      expect(fateNote([fates('全键盘', 'set', 'set')], 'full/j', false)).assertUndefined();
      expect(fateNote([fates('全键盘', 'sign', 'sign')], 'full/j', true)).assertUndefined();
      const unmade: FatesOf = { label: '九键', upright: new Map(), turned: new Map() };
      expect(fateNote([fates('全键盘', 'sign', 'sign'), unmade], 'full/j', false)).assertUndefined();
    });

    it('says the roots fill a key they are shown on, by name where another keyboard draws it (SwipeFates.note)', 0, () => {
      const wubi = fates('全键盘', 'dropped', 'dropped');
      wubi.roots = new Set<string>(['full/j']);
      expect(fateNote([wubi], 'full/j', false)).assertEqual('字根占了位置，键上不显示（滑动照常有效）');
      // the roots fill it though the engine gave the way no fate
      expect(fateNote([wubi], 'full/j', true)).assertEqual('字根占了位置，键上不显示（滑动照常有效）');
      expect(fateNote([wubi, fates('九键', 'set', 'set')], 'full/j', false))
        .assertEqual('全键盘：字根占了位置，键上不显示（滑动照常有效）');
    });

    it('makes a row of keys room for 共用 under them, and only where a key has it', 0, () => {
      expect(capRowHeight([40, 40], [false, false], 12)).assertEqual(40);
      expect(capRowHeight([40, 40], [false, true], 12)).assertEqual(52);
      // a tall key beside a tagged one
      expect(capRowHeight([60, 40], [false, true], 12)).assertEqual(60);
      expect(capRowHeight([], [], 12)).assertEqual(0);
    });
  });
}
