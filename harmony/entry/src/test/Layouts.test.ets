import { describe, expect, it } from '@ohos/hypium';
import type { LayoutUse, UserLayout } from 'libyoumo_ohos.so';
import {
  afterScheme, BoardStyleGroup, boardStyleGroups, ChosenLayouts, CUSTOM, drawnSaid, FULL, keyboardPicked, keyboardPuts, LAYOUTS_GEN, LayoutEntry, layoutFile, LayoutFiles, layoutsIn,
  layoutSettings, LayoutWrite, listedFor, NINE_KEYS, NUMBER_LAYOUT, Offered, SLOTS, splitting, sweepLayouts, TABLE
} from '../main/ets/common/Layouts';
import { ENGLISH, PINYIN, SEMICOLON_SCHEMES, SHUANGPIN, STROKE, TABLE_SETTINGS, TableSettings } from '../main/ets/common/InputMethods';
import { hasKeyboards, keyboardLine, keyboardOf, KeyboardsOffered, keyboardsOf, onNineKeys, slotOf } from '../main/ets/common/KeyboardChoices';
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
    const grouped = slot === 'pinyin' || (slot === 'shuangpin' && scheme === '');
    uses.push({
      // 乱序17's alone is 双拼's under 乱序17
      scheme: scheme, slot: slot, usable: family === 'luan17' ? drawn && slot === 'shuangpin' && scheme === 'Luan17' :
        drawn && !(slot === 'shuangpin' && scheme === 'Luan17') && (family !== 'grouped' || grouped) && (slot !== TABLE || family === 'letters'),
      back: family !== 'grouped' || grouped ? back : slot === 'shuangpin' && scheme === 'MS' ? 'Keys18' : FULL
    });
  }));
  return {
    id: id, name: `名${id}`, family: family, basedOn: family === 'nine' ? 'nine' : family === 'grouped' ? 'k14' : family === 'luan17' ? 'luan17' : 'qwerty',
    problems: text.endsWith('!') ? [{ line: 3, key: 'newer', args: ['9.9'] }] : [], cells: [], version: '1.0',
    uses: uses, typedAs: back, onSplit: id === 'whole' ? 'none' : 'side', ownKeys: family === 'grouped' ? ['ab', 'c'] : [], tables: drawn && family === 'letters' ? ['engine-wubi'] : []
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
    Reflect.set(s, keys[w[0]], w[1]);
  });
}

export default function layoutsTest() {
  describe('Layouts', () => {
    // @Uat("ST-680")
    it('the_input_methods_line_says_the_keyboard_in_use_and_the_others', 0, () => {
      const all = [[FULL, '全键盘'], ['Keys18', '18 键'], [NINE_KEYS, '九键']];
      expect(keyboardLine(all, FULL)).assertEqual('全键盘，可换 18 键、九键');
      expect(keyboardLine(all, NINE_KEYS)).assertEqual('九键，可换全键盘、18 键');
      expect(keyboardLine([all[0]], FULL)).assertEqual('');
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
      put(s, keyboardPicked(s, TABLE, FULL, `${CUSTOM} a`));
      const k = new ChosenLayouts(reader);
      expect(k.choose(s, 0, f)).assertTrue();
      expect(k.drawn('Text', TABLE, 'engine-wubi')?.id).assertEqual('a');
      expect(k.drawn('Text', TABLE, 'engine-erbi')).assertUndefined();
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
      expect(`${afterScheme(s, [g]).length} ${listedFor(s, 'shuangpin', [g]).length}`).assertEqual('0 0');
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
      expect(listedFor(s, 'shuangpin', [m]).map((e: LayoutEntry) => e.id).join()).assertEqual('m');
      // under 小鹤 the full keyboard is drawn and nothing stored: it waits for 乱序17
      s.options = [['ShuangpinProfile', 'Xiaohe']];
      k.choose(s, 2, f);
      expect(k.shuangpin).assertUndefined();
      expect(`${afterScheme(s, [m]).length} ${drawnSaid(s, ['shuangpin'], m)}`).assertEqual('0 （这里用不了，暂用内置的）');
    });

    // @Uat("LS-88")
    it('eachKeyboardsOwnStyleListsTheAppsThenTheUsersAnInputMethodHas', 0, () => {
      const s = new Settings();
      s.layoutsOffered = '@1\npinyin a whole';
      const waits = new LayoutEntry('a', '', undefined);
      const all = [entry('a', 'nine'), entry('b', 'nine'), entry('whole', 'letters')];
      const groups = boardStyleGroups(s, all, ['nine', 'a']);
      expect(groups.map((g: BoardStyleGroup) => g.board).join()).assertEqual('qwerty,nine,k14,k18,luan17,stroke,zhuyin,zhuyin-nine,a,whole');
      expect(`${groups[1].name} ${groups[8].name} ${groups[9].name}`).assertEqual('九键（在用） 名a（自定义）（在用） 名whole（自定义）');
      expect(groups.filter((g: BoardStyleGroup) => !g.splits).map((g: BoardStyleGroup) => g.board).join()).assertEqual('whole');
      // drawn as its base, by whose own style it goes
      expect(boardStyleGroups(s, [waits], []).length).assertEqual(8);
      expect(boardStyleGroups(s, [entry('a', 'nine!')], []).length).assertEqual(8);
      expect(splitting([...all, entry('off', 'nine!'), waits]).map((e: LayoutEntry) => e.id).join()).assertEqual('a,b');
    });

    it('aKeyboardChoiceListsTheLayoutsTurnedOnForItsInputMethod', 0, () => {
      const s = new Settings();
      const a = entry('a', 'letters');
      const n = entry('n', 'nine');
      s.layoutsOffered = '@1\npinyin a\ncantonese t';
      expect(listedFor(s, 'pinyin', [a, n]).map((e: LayoutEntry) => e.id).join()).assertEqual('a');
      expect(listedFor(s, 'english', [a, n]).length).assertEqual(0);
      // a later version's slot is written back as it was
      expect(Offered.of(s).without('a')).assertEqual('@1\ncantonese t');
    });

    it('under乱序17ALayoutWaitingForAnotherSchemeIsNotListedAnd乱序17PickedKeepsIt', 0, () => {
      const a = entry('a', 'letters');
      const m = entry('m', 'luan17');
      const s = new Settings();
      put(s, keyboardPuts('shuangpin', CUSTOM, 'a'));
      s.layoutsOffered = '@1\nshuangpin a m';
      s.options = [['ShuangpinProfile', 'Luan17']];
      expect(listedFor(s, 'shuangpin', [a, m]).map((e: LayoutEntry) => e.id).join()).assertEqual('m');
      // 乱序17's own is marked in its place: picked, nothing is stored
      expect(keyboardPicked(s, 'shuangpin', FULL, FULL).length).assertEqual(0);
      // the user's 乱序17 marked: 乱序17's own picked is stored
      put(s, keyboardPicked(s, 'shuangpin', FULL, `${CUSTOM} m`));
      put(s, keyboardPicked(s, 'shuangpin', `${CUSTOM} m`, FULL));
      expect(s.shuangpinKeyboard).assertEqual(FULL);
      // one of the app's kept for the other schemes
      put(s, keyboardPuts('shuangpin', 'Keys18', ''));
      expect(keyboardPicked(s, 'shuangpin', FULL, FULL).length).assertEqual(0);
    });

    it('theFullKeyboardPickedOverALayoutWhoseFileIsGoneIsStored', 0, () => {
      const s = new Settings();
      put(s, keyboardPuts('pinyin', CUSTOM, 'gone'));
      // marked in its place, the file gone
      expect(listedFor(s, 'pinyin', []).length).assertEqual(0);
      put(s, keyboardPicked(s, 'pinyin', FULL, FULL));
      expect(`${s.pinyinKeyboard}`).assertEqual(FULL);
      // the one stored picked again stores nothing
      expect(keyboardPicked(s, 'pinyin', FULL, FULL).length).assertEqual(0);
    });

    // a slot offered and not drawn is a choice that changes nothing: from what the page stores to what the keyboard draws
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
      expect(drawn.join(' ')).assertEqual(SLOTS.map((slot: string) => `true ${slot}`).join(' '));
    });

    it('the码表ShareOneLayoutAndGoBackToTheFullKeyboard', 0, () => {
      const f = new Files();
      f.write(layoutFile('a'), 'a:letters');
      f.write(layoutFile('n'), 'n:nine');
      const a = entry('a', 'letters');
      const s = new Settings();
      s.layoutsOffered = '@1\ntable a';
      expect(listedFor(s, TABLE, [a, entry('n', 'nine')]).map((e: LayoutEntry) => e.id).join()).assertEqual('a');
      put(s, keyboardPicked(s, TABLE, FULL, `${CUSTOM} a`));
      const k = new ChosenLayouts(reader);
      expect(k.choose(s, 1, f)).assertTrue();
      // the letters alone, no other input method's
      expect([k.drawn('Text', TABLE)?.id, k.drawn('Symbol', TABLE)?.id, k.drawn('Text', 'pinyin')?.id].join()).assertEqual('a,,');
      // replaced by one of another family, then deleted: the app's
      f.write(layoutFile('a'), 'a:nine');
      expect(k.choose(s, 2, f)).assertTrue();
      expect(k.drawn('Text', TABLE)).assertUndefined();
      expect(drawnSaid(s, [TABLE], entry('a', 'letters!'))).assertEqual('（这个版本读不了，暂用内置的）');
      expect(drawnSaid(s, [TABLE], entry('a', 'nine'))).assertEqual('（这里用不了，暂用内置的）');
      put(s, keyboardPicked(s, TABLE, `${CUSTOM} a`, FULL));
      expect(s.tableLayout).assertEqual('');
      expect(keyboardPicked(s, TABLE, FULL, FULL).length).assertEqual(0);
    });

    // 九键's rows, shown while one is
    it('onNineKeysByTheAppsOrALayoutOfTheirFamily', 0, () => {
      const s = new Settings();
      const layouts = [entry('n', 'nine'), entry('l', 'letters')];
      const on = (keyboard: string, layout: string): boolean => {
        s.pinyinKeyboard = keyboard;
        s.pinyinLayout = layout;
        return onNineKeys(s, 'pinyin', layouts);
      };
      expect([on(FULL, ''), on(NINE_KEYS, ''), on('ZhuyinNine', ''), on(CUSTOM, 'n'), on(CUSTOM, 'l'), on(CUSTOM, 'gone')].join())
        .assertEqual('false,true,false,true,false,false');
      expect(onNineKeys(s, 'english', layouts)).assertFalse();
      s.englishKeyboard = NINE_KEYS;
      expect(onNineKeys(s, 'english', layouts)).assertTrue();
    });

    it('every码表ChoosesUnderTheOneSlotAnd笔画UnderNone', 0, () => {
      expect([PINYIN, SHUANGPIN, ENGLISH].map((im: string) => slotOf(im)).join()).assertEqual('pinyin,shuangpin,english');
      expect(TABLE_SETTINGS.map((t: TableSettings) => slotOf(t.im)).join()).assertEqual(TABLE_SETTINGS.map(() => TABLE).join());
      expect(slotOf(STROKE)).assertUndefined();
    });

    it('theToolbarReadsTheLayoutsOnceAChangeHoweverOftenTheInputMethodIsSwitched', 0, () => {
      const f = new Files();
      f.write(layoutFile('a'), 'a:letters');
      const s = new Settings();
      s.layoutsOffered = '@1\ntable a';
      const offered = new KeyboardsOffered();
      const asked = (slot: string): string => `${offered.of(s, slot, () => layoutsIn(f, reader))} ${f.reads}`;
      expect([TABLE, 'english', TABLE, 'pinyin', TABLE].map(asked).join()).assertEqual('true 1,true 1,true 1,true 1,true 1');
      s.layoutsGen = 2;
      expect(asked(TABLE)).assertEqual('true 2');
      // not listed for now: asked again
      s.layoutsGen = 3;
      let threw = false;
      try {
        offered.of(s, TABLE, () => {
          throw new Error('busy');
        });
      } catch (e) {
        threw = true;
      }
      expect(`${threw} ${asked(TABLE)}`).assertEqual('true true 3');
    });

    it('the码表sChoiceWhoseFileIsGoneIsStillListedAndTheFullKeyboardPickedOverIt', 0, () => {
      const s = new Settings();
      expect(hasKeyboards(s, TABLE, () => [])).assertFalse();
      put(s, keyboardPuts(TABLE, CUSTOM, 'gone'));
      expect(hasKeyboards(s, TABLE, () => [])).assertTrue();
      const shown = keyboardOf(s, TABLE, []);
      expect(shown.join()).assertEqual(`${CUSTOM} gone,gone（读不出，暂用内置的）`);
      expect(keyboardsOf(s, TABLE, []).map((k: string[]) => k[0]).join()).assertEqual(`${FULL},${CUSTOM} gone`);
      put(s, keyboardPicked(s, TABLE, shown[0], FULL));
      expect(`${s.tableLayout} ${hasKeyboards(s, TABLE, () => [])}`).assertEqual(' false');
    });

    it('drawnSaidTellsWhereTheAppsKeyboardIsDrawnInPlaceOfTheChosenLayout', 0, () => {
      const a = entry('a', 'letters');
      const refused = entry('r', 'letters!');
      const waiting = new LayoutEntry('w', '', undefined, true);
      // settings where [slot] chose layout [id], under 双拼 scheme [scheme] when there is one
      const chosen = (slot: string, id: string, scheme?: string): Settings => {
        const s = new Settings();
        put(s, keyboardPuts(slot, CUSTOM, id));
        if (scheme !== undefined) {
          s.options = [['ShuangpinProfile', scheme]];
        }
        return s;
      };
      // [why, settings, slot, layout, said]
      const rows: [string, Settings, string, LayoutEntry, string][] = [
        ['chosen and refused by this version', chosen('pinyin', 'r'), 'pinyin', refused, '（这个版本读不了，暂用内置的）'],
        ['its file does not read for now', chosen('english', 'w'), 'english', waiting, '（暂时读不出，暂用内置的）'],
        ['乱序17 brings its own keys: the choice waits for another scheme, nothing to say',
          chosen('shuangpin', 'r', 'Luan17'), 'shuangpin', refused, ''],
        ['refused, but another is chosen', chosen('english', 'w'), 'english', refused, ''],
        ['chosen and drawn', chosen('pinyin', 'a'), 'pinyin', a, '']
      ];
      const said = (r: [string, Settings, string, LayoutEntry, string]): string => drawnSaid(r[1], [r[2]], r[3]);
      const wrong = rows.filter((r: [string, Settings, string, LayoutEntry, string]) => said(r) !== r[4])
        .map((r: [string, Settings, string, LayoutEntry, string]) => `${r[0]}: ${said(r)}`);
      expect(wrong.join('\n')).assertEqual('');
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
