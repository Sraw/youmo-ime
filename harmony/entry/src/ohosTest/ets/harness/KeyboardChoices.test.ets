import { describe, expect, it } from '@ohos/hypium';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { fileIo } from '@kit.CoreFileKit';
import { preferences } from '@kit.ArkData';
import { KeyboardChoice, LayoutPage, LayoutPut, StyleBoard } from 'libyoumo_ohos.so';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase } from './Strict';
import { textOf } from '../../../main/ets/ime/KeyboardActs';
import { keyboardsOffered } from '../../../main/ets/ime/KeyboardPicker';
import { layoutPageOf, pinyinPuts } from '../../../main/ets/common/KeyboardChoices';
import { schemeChosen } from '../../../main/ets/common/Schemes';
import { ENGLISH, PINYIN, SHUANGPIN, SHUANGPIN_SCHEME, storedAs, WUBI } from '../../../main/ets/common/InputMethods';
import { CUSTOM, keyboardPuts, LAYOUTS_OFFERED, LayoutWrite, SHUANGPIN_KEYBOARD, TABLE_LAYOUT } from '../../../main/ets/common/Layouts';
import { Settings } from '../../../main/ets/common/Settings';

type Stored = [string, preferences.ValueType];

// the user's: 26 letters, nine keys, 乱序17's own, one of a later version's and one that is no layout; run() deletes them
async function over(run: (home: string) => void): Promise<void> {
  const context = abilityDelegatorRegistry.getAbilityDelegator().getAppContext();
  const home = `${context.filesDir}/keyboard-choices`;
  const raw = (n: string): string => textOf(context.resourceManager, `scene/${n}.xml`);
  const named = (n: string, was: RegExp, id: string, name: string): string =>
    raw(n).replace(was, `id="${id}" name="${name}" based-on="${n}"`);
  const files: Record<string, string> = {
    'mine': named('qwerty', /id="qwerty" name="[^"]*"/, 'mine', '我的'),
    'my9': named('nine', /id="nine" name="[^"]*"/, 'my9', '我九'),
    'my-17': named('luan17', /id="luan17" name="[^"]*"/, 'my-17', '我十七').replace('family="letters"', 'family="luan17"'),
    'junk': '<keyboard'
  };
  fileIo.mkdirSync(`${home}/layouts`, true);
  try {
    Object.keys(files).forEach((id: string) => {
      const f = fileIo.openSync(`${home}/layouts/${id}.xml`, fileIo.OpenMode.CREATE | fileIo.OpenMode.TRUNC | fileIo.OpenMode.READ_WRITE);
      fileIo.writeSync(f.fd, files[id]);
      fileIo.closeSync(f);
    });
    run(home);
  } finally {
    fileIo.rmdirSync(home);
  }
}

function pageOf(home: string, stored: Stored[]): LayoutPage {
  const app: Map<string, preferences.ValueType> = new Map(stored);
  return layoutPageOf(home, Settings.from((key, fallback) => app.get(key) ?? fallback, (key, fallback) => fallback));
}

export default function keyboardChoicesHarnessTest() {
  describe('KeyboardChoicesHarness', () => {
    // the engine's rule, which Android's and iOS's settings follow; Android's 选键盘 ticks the base of a layout that does not
    // read, where this keyboard's marks the layout as its settings do
    it('aKeyboardIsOfferedMarkedAndStoredByTheSharedRule', 0,
      async () => harnessCase('KeyboardChoicesHarness/aKeyboardIsOfferedMarkedAndStoredByTheSharedRule', async () => {
        const custom = (slot: string, id: string): Stored[] => keyboardPuts(slot, CUSTOM, id).map((w: LayoutWrite): Stored => [w[0], w[1]]);
        const under = (scheme: string): Stored => [storedAs(SHUANGPIN_SCHEME), scheme];
        // [why, input method, stored, 'the one marked; the user's listed']
        const rows: [string, string, Stored[], string][] = [
          ['the user\'s are told from the app\'s', PINYIN, custom('pinyin', 'mine'), 'custom:mine; 我的（自定义）'],
          ['one whose file is gone stays listed and marked for pinyin, as for a table', PINYIN, custom('pinyin', 'gone'),
            'custom:gone; gone（读不出，暂用 全键盘）'],
          ['the same for English', ENGLISH, custom('english', 'gone'), 'custom:gone; gone（读不出，暂用 全键盘）'],
          ['a table\'s says what is drawn', WUBI, custom(WUBI, 'gone'), 'custom:gone; gone（读不出，暂用 全键盘）'],
          ['and by the choice the tables shared', WUBI, [[TABLE_LAYOUT, 'gone']], 'custom:gone; gone（读不出，暂用 全键盘）'],
          ['one that is no layout', PINYIN, custom('pinyin', 'junk'), 'custom:junk; junk（读不出，暂用 全键盘）'],
          ['one of another input method\'s', PINYIN, custom('pinyin', 'my-17'), 'custom:my-17; 我十七（这里用不了，暂用 全键盘）'],
          ['微软 on 14 keys is drawn the 18, which has a ;', SHUANGPIN, [under('MS')].concat(keyboardPuts('shuangpin', 'Keys14', '')), 'Keys18; '],
          ['乱序17 has its own alone', SHUANGPIN, [under('Luan17')], 'none'],
          ['and a choice once one of the user\'s is made from it', SHUANGPIN,
            [under('Luan17'), [LAYOUTS_OFFERED, '@1\nshuangpin my-17']], 'Full; 我十七（自定义）'],
          ['a keyboard it does not have', ENGLISH, keyboardPuts('english', 'Keys18', ''), 'Full; ']
        ];
        const picks: [string, string, Stored[], string, string][] = [
          ['the layout given up stays listed', PINYIN, custom('pinyin', 'mine'), 'NineKeys', 'keyboard_layouts_offered=@1/pinyin mine;pinyin_keyboard=NineKeys'],
          ['a list already kept is left', PINYIN, [[LAYOUTS_OFFERED, '@1\npinyin mine'] as Stored].concat(custom('pinyin', 'mine')), 'Full', 'pinyin_keyboard=Full']
        ];
        const wrong: string[] = [];
        await over((home: string) => {
          rows.forEach((r: [string, string, Stored[], string]) => {
            const k = pageOf(home, r[2]).keyboards(r[1]);
            const own = k?.choices.filter((c: KeyboardChoice) => c.value.startsWith('custom:')).map((c: KeyboardChoice) => c.name).join();
            const said = k === null ? 'none' : `${k.now}; ${own}`;
            if (said !== r[3]) {
              wrong.push(`${r[0]}: ${said}`);
            }
          });
          picks.forEach((r: [string, string, Stored[], string, string]) => {
            const said = pageOf(home, r[2]).choose(r[1], r[3]).map((w: LayoutPut) => `${w.key}=${w.value.replace('\n', '/')}`).join(';');
            if (said !== r[4]) {
              wrong.push(`${r[0]}: ${said}`);
            }
          });
          // 九键's rows, shown while one is
          const nine = (stored: Stored[]): boolean | undefined => pageOf(home, stored).keyboards(PINYIN)?.nine;
          const on = [[], keyboardPuts('pinyin', 'NineKeys', ''), keyboardPuts('pinyin', 'ZhuyinNine', ''), custom('pinyin', 'my9'),
            custom('pinyin', 'mine'), custom('pinyin', 'gone')].map((s: Stored[]) => nine(s)).join();
          if (on !== 'false,true,false,true,false,false') {
            wrong.push(`nine keys: ${on}`);
          }
        });
        expect(wrong.join('\n')).assertEqual('');
      }));

    it('layoutsThatDoNotListForNowHoldUpNoOtherChoice', 0,
      async () => harnessCase('KeyboardChoicesHarness/layoutsThatDoNotListForNowHoldUpNoOtherChoice', async () => {
        const h = await KeyboardHarness.typing(new FakeField(), new Map<string, preferences.ValueType>([
          [storedAs(SHUANGPIN_SCHEME), 'Luan17'], [LAYOUTS_OFFERED, '@1\nshuangpin my-17']]));
        const dir = `${h.store().dataFiles.home()}/layouts`;
        const layout = textOf(abilityDelegatorRegistry.getAbilityDelegator().getAppContext().resourceManager, 'scene/luan17.xml')
          .replace(/id="luan17" name="[^"]*"/, 'id="my-17" name="我十七" based-on="luan17"').replace('family="letters"', 'family="luan17"');
        const write = (path: string, text: string): void => {
          const f = fileIo.openSync(path, fileIo.OpenMode.CREATE | fileIo.OpenMode.TRUNC | fileIo.OpenMode.READ_WRITE);
          fileIo.writeSync(f.fd, text);
          fileIo.closeSync(f);
        };
        // a file in the directory's place
        write(dir, '');
        const unlisted = keyboardsOffered(SHUANGPIN, false);
        const guide = JSON.stringify(pinyinPuts(h.store(), 'NineKeys'));
        await h.put(storedAs(SHUANGPIN_SCHEME), 'MS');
        await h.put(SHUANGPIN_KEYBOARD, 'Keys14');
        const app = JSON.stringify(schemeChosen(h.store(), h.store().read()));
        for (const w of keyboardPuts('shuangpin', CUSTOM, 'my-17')) {
          await h.put(w[0], w[1]);
        }
        const own = schemeChosen(h.store(), h.store().read()).length;
        fileIo.unlinkSync(dir);
        fileIo.mkdirSync(dir);
        write(`${dir}/my-17.xml`, layout);
        // the keyboard's settings as they were: only the listing differs
        const listed = keyboardsOffered(SHUANGPIN, false);
        h.close();
        expect(guide).assertEqual('[["pinyin_keyboard","NineKeys"]]');
        expect(app).assertEqual('[["shuangpin_keyboard","Keys18"]]');
        expect(own).assertEqual(0);
        expect(`${unlisted} ${listed}`).assertEqual('false true');
      }));

    // @Uat("LS-88")
    it('eachKeyboardsOwnStyleListsTheAppsThenTheUsersAnInputMethodHas', 0,
      async () => harnessCase('KeyboardChoicesHarness/eachKeyboardsOwnStyleListsTheAppsThenTheUsersAnInputMethodHas', async () => {
        let boards = '';
        let names: string[] = [];
        let splitting: string[] = [];
        await over((home: string) => {
          const page = pageOf(home, [[LAYOUTS_OFFERED, '@1\npinyin mine my9 junk'] as Stored].concat(keyboardPuts('pinyin', 'NineKeys', '')));
          const all = page.styleBoards([PINYIN]);
          boards = all.map((b: StyleBoard) => b.board).sort().join();
          names = all.map((b: StyleBoard) => b.name);
          splitting = page.splitting();
        });
        expect(boards).assertEqual('k14,k18,luan17,mine,my9,nine,qwerty,stroke,zhuyin,zhuyin-nine');
        expect(`${names.includes('九键（在用）')} ${names.includes('我的（自定义）')}`).assertEqual('true true');
        expect(`${splitting.includes('mine')} ${splitting.includes('junk')}`).assertEqual('true false');
      }));
  });
}
