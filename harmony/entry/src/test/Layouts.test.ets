import { describe, expect, it } from '@ohos/hypium';
import type { LayoutReport, LayoutUse, UserLayout } from 'libyoumo_ohos.so';
import {
  afterDelete, afterSave, afterScheme, afterTicks, builtInUsedSaid, ChosenLayouts, CUSTOM, deleteAsked, FULL, LAYOUTS_GEN, LayoutEntry, layoutExportName,
  layoutFile, LayoutFiles, layoutsIn, LayoutWrite, listedFor, NINE_KEYS, NUMBER_LAYOUT, PINYIN_KEYBOARD, PINYIN_LAYOUT, replacedSaid, unreadSaid, usedSaid
} from '../main/ets/common/Layouts';
import { confirmSaid, findingSaid, refusedSaid } from '../main/ets/common/LayoutTexts';
import { Settings } from '../main/ets/common/Settings';
import { CodedError } from './Settings.test';

// a layout's text here: its family, then ! where it is refused
function read(id: string, text: string): UserLayout | null {
  if (text.length === 0) {
    return null;
  }
  const family = text.replace('!', '');
  const drawn = !text.endsWith('!');
  // as ffi-ohos's layouts.rs judges them: `grouped` the 14 keys, `own` groups of its own
  const back = family === 'nine' ? NINE_KEYS : family === 'grouped' ? 'Keys14' : FULL;
  const uses: LayoutUse[] = [];
  ['', 'MS', 'Luan17'].forEach((scheme: string) => ['pinyin', 'shuangpin', 'english'].forEach((slot: string) => {
    const grouped = slot === 'pinyin' || (slot === 'shuangpin' && scheme === '');
    uses.push({
      scheme: scheme, slot: slot, usable: drawn && !(slot === 'shuangpin' && scheme === 'Luan17') && (family !== 'grouped' || grouped),
      back: family !== 'grouped' || grouped ? back : slot === 'shuangpin' && scheme === 'MS' ? 'Keys18' : FULL
    });
  }));
  return {
    id: id, name: `名${id}`, family: family, basedOn: family === 'nine' ? 'nine' : family === 'grouped' ? 'k14' : 'qwerty',
    problems: text.endsWith('!') ? [{ line: 3, key: 'newer', args: ['9.9'] }] : [], cells: [], version: '1.0',
    uses: uses, typedAs: back, ownKeys: family === 'grouped' ? ['ab', 'c'] : []
  };
}

class Files implements LayoutFiles {
  readonly files: Map<string, string> = new Map();
  reads: number = 0;
  // the code read throws with, 0 for none
  broken: number = 0;

  read(name: string): string {
    this.reads++;
    const text = this.files.get(name);
    if (this.broken > 0 || text === undefined) {
      throw new CodedError(this.broken > 0 ? this.broken : 13900002);
    }
    return text;
  }

  write(name: string, text: string): void {
    this.files.set(name, text);
  }

  remove(name: string): void {
    this.files.delete(name);
  }

  list(dir: string = ''): string[] {
    return Array.from(this.files.keys()).filter((n: string) => n.startsWith(`${dir}/`)).map((n: string) => n.substring(dir.length + 1));
  }

  probe(): void {
  }
}

// the id is the file's in these texts: `<id>:<family>`
function reader(text: string): UserLayout | null {
  const at = text.indexOf(':');
  return at < 0 ? null : read(text.substring(0, at), text.substring(at + 1));
}

function entry(id: string, text: string): LayoutEntry {
  return LayoutEntry.of(id, `${id}:${text}`, reader);
}

function put(s: Settings, writes: LayoutWrite[]): void {
  writes.forEach((w: LayoutWrite) => {
    const keys: Record<string, string> = {
      'pinyin_keyboard': 'pinyinKeyboard', 'pinyin_keyboard_layout': 'pinyinLayout', 'english_keyboard': 'englishKeyboard',
      'shuangpin_keyboard': 'shuangpinKeyboard', 'shuangpin_keyboard_layout': 'shuangpinLayout', 'english_keyboard_layout': 'englishLayout', 'number_keyboard_layout': 'numberLayout', 'symbols_panel_layout': 'symbolsLayout',
      'keyboard_layouts_offered': 'layoutsOffered'
    };
    Reflect.set(s, keys[w[0]], w[1]);
  });
}

export default function layoutsTest() {
  describe('Layouts', () => {
    it('theFilesAreListedByNameAndOneThatDoesNotReadIsShownSo', 0, () => {
      const f = new Files();
      f.write(layoutFile('b-1'), 'b-1:letters');
      f.write(layoutFile('a'), 'a:nine');
      // renamed by hand: not this layout
      f.write(layoutFile('c'), 'x:letters');
      f.write('layouts/a.xml.tmp', '');
      f.write('layouts/../b.xml', 'x');
      f.write('words.json', '');
      const all = layoutsIn(f, reader);
      expect(all.map((e: LayoutEntry) => `${e.name} ${e.layout?.family}`).join()).assertEqual('c undefined,名a nine,名b-1 letters');
      expect(f.files.has('layouts/a.xml.tmp')).assertFalse();
      expect(f.files.has('words.json')).assertTrue();
      let refused = false;
      try {
        layoutFile('../a');
      } catch (e) {
        refused = true;
      }
      expect(refused).assertTrue();
      // a file that cannot be read now is not one that holds no layout
      f.broken = 13900005;
      expect(layoutsIn(f, reader).every((e: LayoutEntry) => e.waits)).assertTrue();
      expect(all.some((e: LayoutEntry) => e.waits)).assertFalse();
      expect(unreadSaid(all[0])).assertEqual('这个布局的文件读不出，只能删除。');
      expect(layoutExportName('../我的/布局.')).assertEqual('_我的_布局.layout');
    });

    it('theKeyboardDrawsTheOneChosenAndReadsItOnceWhileItsFileIsAsItWas', 0, () => {
      const f = new Files();
      f.write(layoutFile('a'), 'a:letters');
      f.write(layoutFile('n'), 'n:nine');
      f.write(layoutFile('p'), 'p:number');
      const s = new Settings();
      const k = new ChosenLayouts(reader);
      expect(k.choose(s, 0, f)).assertFalse();
      s.pinyinKeyboard = CUSTOM;
      s.pinyinLayout = 'a';
      s.numberLayout = 'p';
      expect(k.choose(s, 1, f)).assertTrue();
      expect(k.nine).assertFalse();
      expect([k.drawn('Text', 'pinyin')?.id, k.drawn('Text', 'english')?.id, k.drawn('Nine', 'pinyin')?.id, k.drawn('Number', 'english')?.id,
        k.drawn('Symbol', 'pinyin')?.id].join()).assertEqual('a,,,p,');
      const reads = f.reads;
      expect(k.choose(s, 1, f)).assertFalse();
      expect(f.reads).assertEqual(reads);
      // another file's change does not draw it anew
      expect(k.choose(s, 2, f)).assertFalse();
      expect(f.reads).assertEqual(reads + 2);
      // not readable for now: the last one; gone: the app's
      f.broken = 13900005;
      expect(k.choose(s, 3, f)).assertFalse();
      expect(k.drawn('Text', 'pinyin')?.id).assertEqual('a');
      f.broken = 0;
      f.remove(layoutFile('a'));
      expect(k.choose(s, 3, f)).assertTrue();
      expect(k.drawn('Text', 'pinyin')).assertUndefined();
      s.pinyinLayout = 'n';
      k.choose(s, 3, f);
      expect(k.nine).assertTrue();
      expect(k.drawn('Nine', 'pinyin')?.id).assertEqual('n');
      // refused under this version's rules: its base, the app's nine keys
      f.write(layoutFile('n'), 'n:nine!');
      k.choose(s, 4, f);
      expect(k.nine).assertTrue();
      expect(k.drawn('Nine', 'pinyin')).assertUndefined();
    });

    it('ticksTurnALayoutOnAndOffAndDeletingItGoesBackToItsBase', 0, () => {
      const s = new Settings();
      const n = entry('n', 'nine');
      const a = entry('a', 'letters');
      const l = a.layout as UserLayout;
      s.layoutsOffered = '@1\npinyin b\ntable t';
      put(s, afterTicks(s, l, ['pinyin', 'english'], ['pinyin'], true));
      expect(s.layoutsOffered).assertEqual('@1\npinyin b a\ntable t');
      expect(`${s.pinyinKeyboard} ${s.pinyinLayout} ${s.englishKeyboard}`).assertEqual('Custom a Full');
      expect(usedSaid(s, a)).assertEqual('用在：拼音');
      // chosen, but this version does not draw it
      expect(usedSaid(s, entry('a', 'letters!'))).assertEqual('用在：拼音（这个版本读不了，暂用内置的）');
      expect(usedSaid(s, new LayoutEntry('a', '', undefined, true))).assertEqual('用在：拼音（暂时读不出，暂用内置的）');
      // left ticked, another keyboard picked meanwhile stays
      s.pinyinKeyboard = NINE_KEYS;
      put(s, afterTicks(s, l, ['pinyin', 'english'], ['pinyin', 'english'], false));
      expect(`${s.pinyinKeyboard} ${s.englishKeyboard} ${s.englishLayout}`).assertEqual('NineKeys Custom a');
      expect(listedFor(s, 'pinyin', [a, n]).length).assertEqual(1);
      put(s, afterTicks(s, l, ['pinyin', 'english'], [], false));
      expect(`${s.layoutsOffered} ${s.englishKeyboard}`).assertEqual('@1\npinyin b\ntable t Full');

      // the layout is written before the keyboard that names it
      expect(afterTicks(s, l, ['pinyin'], ['pinyin'], true).map((w: LayoutWrite) => w[0]).slice(1).join())
        .assertEqual(`${PINYIN_LAYOUT},${PINYIN_KEYBOARD}`);
      put(s, afterTicks(s, n.layout as UserLayout, ['pinyin'], ['pinyin'], true));
      s.numberLayout = 'n';
      expect(deleteAsked(s, n)).assertEqual('删除「名n」吗？数字键盘正在用它，删掉后换回内置的。');
      s.numberLayout = '';
      expect(deleteAsked(s, n)).assertEqual('删除「名n」吗？拼音正在用它，删掉后拼音换回 九键。');
      s.numberLayout = 'n';
      put(s, afterDelete(s, 'n', n.layout));
      expect(`${s.pinyinKeyboard},${s.numberLayout},${s.layoutsOffered}`).assertEqual('NineKeys,,@1\npinyin b\ntable t');
    });

    it('aLayoutReplacedByOneAnInputMethodCannotTypeOnGoesBack', 0, () => {
      const s = new Settings();
      s.pinyinKeyboard = s.englishKeyboard = CUSTOM;
      s.pinyinLayout = s.englishLayout = 'a';
      const nine = entry('a', 'nine').layout as UserLayout;
      expect(replacedSaid(s, nine)).assertEqual('');
      const grouped = entry('a', 'grouped').layout as UserLayout;
      expect(replacedSaid(s, grouped)).assertEqual('这一版英文用不了，导入后英文换回 全键盘。');
      put(s, afterSave(s, grouped, false));
      expect(`${s.pinyinKeyboard} ${s.englishKeyboard}`).assertEqual('Custom Full');
    });

    it('aGroupedLayoutIsPinyinsAnd双拼sBySchemeAndItsGroupsGoToTheEngine', 0, () => {
      const f = new Files();
      f.write(layoutFile('g'), 'g:grouped');
      const s = new Settings();
      s.pinyinKeyboard = s.shuangpinKeyboard = CUSTOM;
      s.pinyinLayout = s.shuangpinLayout = 'g';
      const g = entry('g', 'grouped');
      const k = new ChosenLayouts(reader);
      k.choose(s, 1, f);
      expect(`${k.pinyinKeyboard} ${k.shuangpinKeyboard} ${k.ownKeys.join()}`).assertEqual('Keys14 Keys14 ab,c');
      expect([k.drawn('Pinyin14', 'pinyin')?.id, k.drawn('Shuangpin14', 'shuangpin')?.id, k.drawn('Text', 'english')?.id,
        k.drawn('ZhuyinNine', 'pinyin')?.id, k.drawn('Text', '')?.id].join()).assertEqual('g,g,,,');
      expect(afterScheme(s, [g]).length).assertEqual(0);
      // 乱序17's own keys: the choice waits for another scheme
      s.options = [['ShuangpinProfile', 'Luan17']];
      k.choose(s, 1, f);
      expect(k.shuangpin).assertUndefined();
      expect(`${afterScheme(s, [g]).length} ${listedFor(s, 'shuangpin', [g]).length} ${usedSaid(s, g)}`).assertEqual('0 0 用在：拼音、双拼');
      // 微软 types ; which no key of the 14 has
      s.options = [['ShuangpinProfile', 'MS']];
      k.choose(s, 1, f);
      expect(k.shuangpinKeyboard).assertEqual('Keys18');
      put(s, afterScheme(s, [g]));
      expect(`${s.shuangpinKeyboard} ${s.pinyinKeyboard}`).assertEqual('Keys18 Custom');
      expect(deleteAsked(s, g)).assertEqual('删除「名g」吗？拼音正在用它，删掉后拼音换回 14 键。');
    });

    it('thePanelsSayWhichIsDrawn', 0, () => {
      const s = new Settings();
      const p = entry('p', 'number');
      expect(builtInUsedSaid(s, 'number', [p])).assertEqual('用在：数字键盘');
      s.numberLayout = 'p';
      expect(builtInUsedSaid(s, 'number', [p])).assertEqual('');
      expect(usedSaid(s, p)).assertEqual('用在：数字键盘');
      // replaced by a layout of another kind: said, and no longer chosen
      const letters = entry('p', 'letters').layout as UserLayout;
      expect(replacedSaid(s, letters)).assertEqual('这一版数字键盘用不了，导入后数字键盘换回内置的。');
      expect(afterSave(s, letters, false).some((w: LayoutWrite) => w[0] === NUMBER_LAYOUT && w[1] === '')).assertTrue();
      expect(replacedSaid(s, p.layout as UserLayout)).assertEqual('');
      expect(usedSaid(s, entry('p', 'number!'))).assertEqual('用在：数字键盘（读不出，暂用内置的）');
      expect(usedSaid(s, entry('p', ''))).assertEqual('用在：数字键盘（读不出，暂用内置的）');
      expect(builtInUsedSaid(s, 'number', [])).assertEqual('用在：数字键盘（选的布局不见了，暂用内置的）');
    });

    it('theSettingsHoldThem', 0, () => {
      const app: Record<string, string | number> = {
        'pinyin_keyboard': CUSTOM, 'pinyin_keyboard_layout': 'a', 'english_keyboard': NINE_KEYS
      };
      app[LAYOUTS_GEN] = 5;
      app[NUMBER_LAYOUT] = 'p';
      const s = Settings.from((key, fallback) => app[key] ?? fallback, (key, fallback) => fallback);
      expect(`${s.pinyinKeyboard} ${s.pinyinLayout} ${s.numberLayout} ${s.layoutsGen}`).assertEqual('Custom a p 5');
      expect(s.englishKeyboard).assertEqual(NINE_KEYS);
    });

    it('theTextsSaid', 0, () => {
      expect(findingSaid({ line: 12, key: 'held', args: ['a/x', 'k18'] })).assertEqual('第 12 行：a/x 是 18 键的键，这里写的长按、角标、滑动不起作用');
      expect(findingSaid({ line: 0, key: 'too-big', args: ['70000', '65536'] })).assertEqual('文件 70000 字节，超过 64 KB');
      expect(findingSaid({ line: 0, key: 'lacks', args: ['digits', '1 2'] })).assertEqual('没有数字键 1 2');
      expect(findingSaid({ line: 0, key: 'later', args: ['x'] })).assertEqual('later x');
      const r: LayoutReport = { errors: [], warnings: [{ line: 0, key: 'commits', args: ['6'] }, { line: 0, key: 'narrow', args: ['q'] }],
        ims: ['pinyin', 'shuangpin', 'english'], commits: ['1', '2', '3', '4', '5', '6'],
        actions: [{ key: '粘贴', gesture: 'send', action: 'shortcut:paste' }, { key: 'x', gesture: 'swipe-up', action: '1' }] };
      const l = entry('a', 'letters').layout as UserLayout;
      expect(confirmSaid(l, r, l, '')).assertEqual('替换已有的『名a』1.0 → 1.0\n版本：1.0\n能用在：拼音、双拼、英文的键盘\n' +
        '这个布局里有 6 个键会直接打出写好的文字：「1」、「2」、「3」、「4」、「5」，还有 1 个\n鸿蒙版还不支持这些键的动作：「粘贴」点按\n注意：\n· 键「q」很窄，可能不好按');
      for (let i = 0; i < 7; i++) {
        r.errors.push({ line: i, key: 'narrow', args: ['q'] });
      }
      expect(refusedSaid(r).split('\n').length).assertEqual(6);
      expect(refusedSaid(r).endsWith('……还有 2 条')).assertTrue();
    });
  });
}
