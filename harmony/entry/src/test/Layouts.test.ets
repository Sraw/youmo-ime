import { describe, expect, it } from '@ohos/hypium';
import type { KeyboardChoice, KeyboardChoices, LayoutUse, UserLayout } from 'libyoumo_ohos.so';
import {
  afterScheme, ChosenLayouts, CUSTOM, FULL, keyboardPuts, LAYOUTS_GEN, LayoutEntry, layoutFile, LayoutFiles, layoutsIn,
  layoutSettings, LayoutWrite, NINE_KEYS, NUMBER_LAYOUT, SLOTS, sweepLayouts, TABLE_IMS, tableKeyboardKey, tableLayoutKey
} from '../main/ets/common/Layouts';
import { CANGJIE, ENGLISH, ERBI, PINYIN, SEMICOLON_SCHEMES, SHUANGPIN, STROKE, WUBI } from '../main/ets/common/InputMethods';
import { keyboardLine, slotOf } from '../main/ets/common/KeyboardChoices';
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
  ['', 'MS', 'Luan17'].forEach((scheme: string) => SLOTS.forEach((slot: string) => {
    const grouped = slot === 'pinyin' || (slot === 'shuangpin' && scheme === '') || TABLE_IMS.includes(slot);
    // 二笔's ; is on none of them
    const lacks = slot === ERBI;
    uses.push({
      // 乱序17's alone is 双拼's under 乱序17
      scheme: scheme, slot: slot, usable: family === 'luan17' ? drawn && slot === 'shuangpin' && scheme === 'Luan17' :
        drawn && !(slot === 'shuangpin' && scheme === 'Luan17') && (family !== 'grouped' || grouped) && !lacks,
      back: family !== 'grouped' || grouped ? back : slot === 'shuangpin' && scheme === 'MS' ? 'Keys18' : FULL
    });
  }));
  return {
    id: id, name: `名${id}`, family: family, basedOn: family === 'nine' ? 'nine' : family === 'grouped' ? 'k14' : family === 'luan17' ? 'luan17' : 'qwerty',
    problems: text.endsWith('!') ? [{ line: 3, key: 'newer', args: ['9.9'] }] : [], cells: [], version: '1.0',
    uses: uses, typedAs: back, onSplit: id === 'whole' ? 'none' : 'side', ownKeys: family === 'grouped' ? ['ab', 'c'] : [], tables: drawn ? TABLE_IMS.filter((im: string) => im !== ERBI) : []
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
      'shuangpin_keyboard': 'shuangpinKeyboard', 'shuangpin_keyboard_layout': 'shuangpinLayout', 'english_keyboard_layout': 'englishLayout', 'table_keyboard_layout': 'tableLayout', 'number_keyboard_layout': 'numberLayout', 'symbols_panel_layout': 'symbolsLayout',
      'keyboard_layouts_offered': 'layoutsOffered'
    };
    const table = TABLE_IMS.find((im: string) => w[0] === tableKeyboardKey(im) || w[0] === tableLayoutKey(im));
    if (table !== undefined) {
      (w[0] === tableKeyboardKey(table) ? s.tableKeyboards : s.tableLayouts)[table] = w[1] as string;
      return;
    }
    Reflect.set(s, keys[w[0]], w[1]);
  });
}

export default function layoutsTest() {
  describe('Layouts', () => {
    // @Uat("ST-680")
    it('the_input_methods_line_says_the_keyboard_in_use_and_the_others', 0, () => {
      const all = (now: string, count: number = 3): KeyboardChoices => ({
        choices: [[FULL, '全键盘'], ['Keys18', '18 键'], [NINE_KEYS, '九键']].slice(0, count)
          .map((k: string[]): KeyboardChoice => ({ value: k[0], name: k[1] })),
        now: now, nine: now === NINE_KEYS
      });
      expect(keyboardLine(all(FULL))).assertEqual('全键盘，可换 18 键、九键');
      expect(keyboardLine(all(NINE_KEYS))).assertEqual('九键，可换全键盘、18 键');
      expect(`${keyboardLine(all(FULL, 1))}${keyboardLine(null)}`).assertEqual('');
    });

    it('theFilesAreListedByNameAndOneThatDoesNotReadIsShownSo', 0, () => {
      const f = new Files();
      f.write(layoutFile('b-1'), 'b-1:letters');
      f.write(layoutFile('a'), 'a:nine');
      // renamed by hand: not this layout
      f.write(layoutFile('c'), 'x:letters');
      f.write('layouts/a.xml.tmp', '');
      f.write('layouts/../b.xml', 'x');
      f.write('words.json', '');
      // the keyboard's look leaves another process's save alone
      expect(layoutsIn(f, reader).length).assertEqual(3);
      expect(f.files.has('layouts/a.xml.tmp')).assertTrue();
      sweepLayouts(f);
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
    });

    // @Uat("KB-495")
    it('aTableWhoseKeysTheLayoutLacksIsTypedOnTheFullKeyboard', 0, () => {
      const f = new Files();
      f.write(layoutFile('a'), 'a:letters');
      const s = new Settings();
      put(s, keyboardPuts(WUBI, CUSTOM, 'a'));
      put(s, keyboardPuts(ERBI, CUSTOM, 'a'));
      const k = new ChosenLayouts(reader);
      expect(k.choose(s, 0, f)).assertTrue();
      expect(k.drawn('Text', WUBI)?.id).assertEqual('a');
      expect(k.drawn('Text', ERBI)).assertUndefined();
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

    it('aGroupedLayoutIsPinyinsAnd双拼sBySchemeAndItsGroupsGoToTheEngine', 0, () => {
      const f = new Files();
      f.write(layoutFile('g'), 'g:grouped');
      const s = new Settings();
      s.pinyinKeyboard = s.shuangpinKeyboard = CUSTOM;
      s.pinyinLayout = s.shuangpinLayout = 'g';
      const g = entry('g', 'grouped');
      const k = new ChosenLayouts(reader);
      k.choose(s, 1, f);
      expect(`${k.pinyinKeyboard} ${k.shuangpinKeyboard} ${k.ownKeys('pinyin').join()}`).assertEqual('Keys14 Keys14 ab,c');
      expect(k.ownKeys('shuangpin').join()).assertEqual('ab,c');
      expect([k.drawn('Pinyin14', 'pinyin')?.id, k.drawn('Shuangpin14', 'shuangpin')?.id, k.drawn('Text', 'english')?.id,
        k.drawn('ZhuyinNine', 'pinyin')?.id, k.drawn('Text', '')?.id].join()).assertEqual('g,g,,,');
      expect(afterScheme(s, [g]).length).assertEqual(0);
      // 乱序17's own keys: the choice waits for another scheme
      s.options = [['ShuangpinProfile', 'Luan17']];
      k.choose(s, 1, f);
      expect(k.shuangpin).assertUndefined();
      expect(afterScheme(s, [g]).length).assertEqual(0);
      // 微软 types ; which no key of the 14 has
      s.options = [['ShuangpinProfile', 'MS']];
      k.choose(s, 1, f);
      expect(k.shuangpinKeyboard).assertEqual('Keys18');
      put(s, afterScheme(s, [g]));
      expect(`${s.shuangpinKeyboard} ${s.pinyinKeyboard}`).assertEqual('Keys18 Custom');
    });

    // @Uat("SP-116")
    it('aSchemeOfTheUsersWithASemicolonIsOfferedWhat微软Is', 0, () => {
      const f = new Files();
      f.write(layoutFile('g'), 'g:grouped');
      const s = new Settings();
      put(s, keyboardPuts('shuangpin', CUSTOM, 'g'));
      s.options = [['ShuangpinProfile', 'own-3f9a1c07']];
      const k = new ChosenLayouts(reader);
      k.choose(s, 1, f);
      expect(k.shuangpinKeyboard).assertEqual('Keys14');
      SEMICOLON_SCHEMES.add('own-3f9a1c07');
      k.choose(s, 1, f);
      const marked = k.shuangpinKeyboard;
      SEMICOLON_SCHEMES.delete('own-3f9a1c07');
      expect(marked).assertEqual('Keys18');
    });

    it('a乱序17LayoutIs双拼sUnder乱序17AndWaitsUnderAnother', 0, () => {
      const f = new Files();
      f.write(layoutFile('m'), 'm:luan17');
      const s = new Settings();
      put(s, keyboardPuts('shuangpin', CUSTOM, 'm'));
      s.options = [['ShuangpinProfile', 'Luan17']];
      const m = entry('m', 'luan17');
      const k = new ChosenLayouts(reader);
      k.choose(s, 1, f);
      expect(`${k.drawn('Luan17', 'shuangpin')?.id} ${k.drawn('Text', 'shuangpin')?.id}`).assertEqual('m undefined');
      // under 小鹤 the full keyboard is drawn and nothing stored: it waits for 乱序17
      s.options = [['ShuangpinProfile', 'Xiaohe']];
      k.choose(s, 2, f);
      expect(k.shuangpin).assertUndefined();
      expect(afterScheme(s, [m]).length).assertEqual(0);
    });

    // a slot offered and not drawn is a choice that changes nothing: from what the page stores to what the keyboard draws;
    // 二笔 is not offered these, which lack its ;
    it('aLayoutIsDrawnForEverySlotItMayBeChosenFor', 0, () => {
      const f = new Files();
      f.write(layoutFile('a'), 'a:letters');
      const drawn = SLOTS.map((slot: string): string => {
        const app: Map<string, string> = new Map(keyboardPuts(slot, CUSTOM, 'a') as [string, string][]);
        const s = Settings.from((key, fallback) => app.get(key) ?? fallback, (key, fallback) => fallback);
        // the page made next is told of it
        const told = Array.from(app.keys()).every((k: string) => layoutSettings(s)[k] === app.get(k));
        const k = new ChosenLayouts(reader);
        k.choose(s, 1, f);
        return `${told} ${SLOTS.filter((other: string) => k.drawn('Text', other)?.id === 'a').join()}`;
      });
      expect(drawn.join(' ')).assertEqual(SLOTS.map((slot: string) => `true ${slot === ERBI ? '' : slot}`).join(' '));
    });

    it('each码表HasItsOwnKeyboardAndOneThatNeverChoseTheirOldOne', 0, () => {
      const f = new Files();
      f.write(layoutFile('a'), 'a:letters');
      f.write(layoutFile('n'), 'n:nine');
      const s = new Settings();
      // up to 0.8.0: one layout of the full keyboard for them all
      s.tableLayout = 'a';
      const k = new ChosenLayouts(reader);
      expect(k.choose(s, 1, f)).assertTrue();
      expect([k.drawn('Text', WUBI)?.id, k.drawn('Text', CANGJIE)?.id, k.drawn('Text', 'pinyin')?.id].join()).assertEqual('a,a,');
      // 五笔 on the 18 keys, 仓颉 as it was
      put(s, keyboardPuts(WUBI, 'Keys18', ''));
      expect(k.choose(s, 1, f)).assertTrue();
      expect([k.tableKeyboard(WUBI), k.drawn('Text', WUBI)?.id, k.drawn('Text', CANGJIE)?.id].join()).assertEqual('Keys18,,a');
      put(s, keyboardPuts(WUBI, CUSTOM, 'n'));
      expect(k.choose(s, 1, f)).assertTrue();
      expect([k.tableKeyboard(WUBI), k.drawn('Nine', WUBI)?.id, k.drawn('Nine', CANGJIE)?.id].join()).assertEqual('NineKeys,n,');
      put(s, keyboardPuts(CANGJIE, FULL, ''));
      k.choose(s, 1, f);
      expect(k.drawn('Text', CANGJIE)).assertUndefined();
    });

    it('every码表ChoosesForItselfAnd笔画NotAtAll', 0, () => {
      expect([PINYIN, SHUANGPIN, ENGLISH].map((im: string) => slotOf(im)).join()).assertEqual('pinyin,shuangpin,english');
      expect(TABLE_IMS.map((im: string) => slotOf(im)).join()).assertEqual(TABLE_IMS.join());
      expect(slotOf(STROKE)).assertUndefined();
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
  });
}
