// 搜索设置 on the app's own pages: the App's ability beside the test's, so its router and its windows.
import { abilityDelegatorRegistry, Component, Driver, ON } from '@kit.TestKit';
import { preferences } from '@kit.ArkData';
import { UIAbility } from '@kit.AbilityKit';
import { router as routing, UIContext, window } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { describe, expect, it } from '@ohos/hypium';
import { FoundSetting, SettingsFinder } from 'libyoumo_ohos.so';
import { ENABLED_METHODS, HOME_PAGE, INPUT_METHODS } from '../../../main/ets/common/InputMethods';
import { LIT_KEY, SearchAim } from '../../../main/ets/common/SearchAim';
import { askOf, FIRST_PAGE, pageUrl, rowId } from '../../../main/ets/common/SearchPlaces';
import { SettingsStore, Writer } from '../../../main/ets/common/Settings';
import { afterCase, harnessCase, present } from './Strict';

const BUNDLE = 'io.github.sraw.youmo';

// what shows every row there is but those of KEPT_OFF
const ALL_SHOWN: [string, preferences.ValueType][] = [
  [ENABLED_METHODS, JSON.stringify(INPUT_METHODS.map((m: string[]) => m[0]))], ['pinyin_keyboard', 'NineKeys'], ['english_keyboard', 'NineKeys'],
  ['key_drawing', 'StrokeFilter'], ['engine/AuxCode', 'Imported'], ['fuzzy', '["IN_ING"]']
];
// there with a layout for 码表, or once some are blocked: the row that shows it is lit
const KEPT_OFF: string[] = ['table_keyboard_layout', 'table_blocks'];
// drawn with the group's shared data alone, which a build without the AGC profile has not
const SHARED_ONLY: string[] = ['learning_clear_learned', 'learning_backups', 'export_user_data', 'import_user_data', 'restore_undo'];

function pause(ms: number): Promise<void> {
  return new Promise<void>((done: () => void) => {
    setTimeout(done, ms);
  });
}

async function until(done: () => boolean, ms: number): Promise<boolean> {
  const end = Date.now() + ms;
  while (!done() && Date.now() < end) {
    await pause(30);
  }
  return done();
}

async function reach(what: string, done: () => boolean, ms: number): Promise<void> {
  if (!await until(done, ms)) {
    throw new Error(`never: ${what}`);
  }
}

// what is typed in, inside the component of our id, which has no text
const INPUT = ON.type('SearchField');

// [words] in place of what is in the search's field
async function type(driver: Driver, words: string): Promise<void> {
  const field = async (): Promise<Component> => present(await driver.findComponent(INPUT), 'the field');
  for (let i = 0; i < 3 && await (await field()).getText() !== words; i++) {
    await (await field()).clearText();
    await pause(500);
    await (await field()).inputText(words);
    await pause(500);
  }
}

function lit(): string {
  return AppStorage.get<string>(LIT_KEY) ?? '';
}

class App {
  readonly ability: UIAbility;
  readonly ui: UIContext;

  constructor(ability: UIAbility, ui: UIContext) {
    this.ability = ability;
    this.ui = ui;
  }

  static async open(puts: [string, preferences.ValueType][]): Promise<App> {
    const delegator = abilityDelegatorRegistry.getAbilityDelegator();
    // as the keyboard asks for the first page, which no guide of a new install then covers
    await delegator.startAbility({ bundleName: BUNDLE, abilityName: 'EntryAbility', parameters: { 'page': HOME_PAGE } });
    let seen: UIAbility | undefined = undefined;
    for (let i = 0; i < 100 && seen?.context.abilityInfo.name !== 'EntryAbility'; i++) {
      await pause(100);
      try {
        seen = await delegator.getCurrentTopAbility();
      } catch (e) {
        // none is up yet
      }
    }
    const top = present(seen, 'ability');
    expect(top.context.abilityInfo.name).assertEqual('EntryAbility');
    afterCase(() => App.close(top));
    // in the app's own directory, which the test's context has not; its pages read them as they open
    const store = SettingsStore.of(top.context, Writer.APP);
    // unread till the app has looked for the shared directory
    await reach('the settings', () => store.appValues() !== undefined, 8000);
    await store.change(puts, []);
    afterCase(() => store.change([], puts.map((p: [string, preferences.ValueType]) => p[0])));
    const ui = (await window.getLastWindow(top.context)).getUIContext();
    await reach('the first page', () => ui.getFrameNodeById('open-settings') !== null, 10000);
    return new App(top, ui);
  }

  // till it is gone: the next case would be given it as the one on top, and lose it meanwhile
  static async close(ability: UIAbility): Promise<void> {
    const delegator = abilityDelegatorRegistry.getAbilityDelegator();
    let gone = false;
    const monitor: abilityDelegatorRegistry.AbilityMonitor = {
      abilityName: 'EntryAbility', moduleName: 'entry', onAbilityDestroy: () => {
        gone = true;
      }
    };
    await delegator.addAbilityMonitor(monitor);
    await ability.context.terminateSelf();
    await reach('the app closed', () => gone, 8000);
    await delegator.removeAbilityMonitor(monitor);
  }

  there(id: string): boolean {
    const node = this.ui.getFrameNodeById(id);
    return node !== null && node.isAttached();
  }

  // as the search does it
  async opened(f: FoundSetting): Promise<string> {
    AppStorage.setOrCreate(LIT_KEY, '');
    const router = this.ui.getRouter();
    await router.pushUrl({ url: pageUrl(f), params: askOf(f, Date.now()) });
    await until(() => lit().length > 0, 9000);
    const id = lit();
    router.back();
    await pause(450);
    return id;
  }
}

export default function searchHarnessTest() {
  describe('SearchHarness', () => {
    // @Uat("ST-158", "ST-167", "ST-194")
    it('whatIsFoundByWhichWords', 0, async () => harnessCase('SearchHarness/whatIsFoundByWhichWords', () => {
      const find = (words: string, tables: boolean = false): FoundSetting[] =>
        new SettingsFinder(false, 'MEDIUM', tables).find(words, ['engine-pinyin', 'keyboard-us']);
      expect(`${find('震动')[0].row} ${find('震动')[0].said.includes('也叫 震动')}`).assertEqual('haptic_on_keypress true');
      expect(`${find('罕见字')[0].page} ${find('夜间模式')[0].row} ${find('键盘高度')[0].row}`)
        .assertEqual('RareChars follow_system_dark_mode keyboard_height_level');
      // 全部字根's own words name it
      expect(find('键盘高度').some((f: FoundSetting) => f.id.startsWith('value:') && !f.id.includes('/KeyLabels=Roots'))).assertFalse();
      const reset = present(new SettingsFinder(false, 'MEDIUM', false).all().find((f: FoundSetting) => f.id === 'pref:toolbar/reset'), 'the reset');
      expect(`${reset.row}|${reset.said.endsWith('右上角')}`).assertEqual('|true');
      const tables = (on: boolean): number => find('键盘', on).filter((f: FoundSetting) => f.row === 'table_keyboard_layout').length;
      expect(`${tables(false)} ${tables(true)}`).assertEqual('0 1');
    }));

    // @Uat("ST-168")
    it('everyResultHasAPageAndARow', 0, async () => harnessCase('SearchHarness/everyResultHasAPageAndARow', async () => {
      const app = await App.open(ALL_SHOWN);
      const shared = SettingsStore.of(app.ability.context, Writer.APP).shared;
      const all = new SettingsFinder(false, 'MEDIUM', true).all();
      expect(all.length > 150).assertTrue();
      const seen: Set<string> = new Set();
      const wrong: string[] = [];
      const cards: Map<string, string> = new Map();
      for (const f of all) {
        if (pageUrl(f).length === 0) {
          wrong.push(`${f.id}: no page`);
          continue;
        }
        const id = rowId(f.page, f.row, f.im);
        if (f.row.length > 0 && id.length === 0) {
          wrong.push(`${f.id}: no row named`);
          continue;
        }
        // one setting on two input methods' cards is two rows
        if (id.length > 0 && f.im.length > 0) {
          const other = cards.get(id);
          if (other !== undefined && other !== f.im) {
            wrong.push(`${f.im}: ${id} is ${other}'s`);
          }
          cards.set(id, f.im);
        }
        // the first page is under the search: thePackIsOnTheFirstPage
        if (pageUrl(f) === FIRST_PAGE || f.row.length === 0 || seen.has(`${f.page}/${id}`)) {
          continue;
        }
        seen.add(`${f.page}/${id}`);
        const off = KEPT_OFF.includes(f.row);
        if (!shared && SHARED_ONLY.includes(f.row)) {
          continue;
        }
        const at = await app.opened(f);
        if (at.length === 0 || (at === id) === off) {
          wrong.push(`${f.page}/${f.row}: ${at} lit of ${id}`);
          hilog.warn(0x5970, 'youmo', 'search: %{public}s', wrong[wrong.length - 1]);
        }
      }
      hilog.info(0x5970, 'youmo', 'search: %{public}d rows, shared %{public}s', seen.size, `${shared}`);
      expect(seen.size > 100).assertTrue();
      expect(wrong.join('; ')).assertEqual('');
    }));

    // @Uat("ST-02", "ST-47")
    it('aResultIsTappedLitAndBackAmongTheResults', 0, async () => harnessCase('SearchHarness/aResultIsTappedLitAndBackAmongTheResults', async () => {
      const app = await App.open([]);
      const driver = Driver.create();
      const tap = async (id: string): Promise<void> => {
        await reach(id, () => app.there(id), 8000);
        await pause(500);
        const c: Component = present(await driver.findComponent(ON.id(id)), id);
        await c.click();
      };
      await tap('open-settings');
      await tap('settings-search');
      await until(() => app.there('search-field'), 8000);
      expect(app.there('search-none')).assertFalse();
      await type(driver, '没有这样的设置');
      await reach('app.there(search-none)', () => app.there('search-none'), 5000);
      await type(driver, '邮箱后缀');
      await reach('app.there(found-pref:address_email_suffixes)', () => app.there('found-pref:address_email_suffixes'), 5000);
      AppStorage.setOrCreate(LIT_KEY, '');
      await tap('found-pref:address_email_suffixes');
      await reach('lit().length > 0', () => lit().length > 0, 8000);
      expect(lit()).assertEqual('addresses-email');
      app.ui.getRouter().back();
      await reach('app.ui.getRouter().getState().name === SettingsSearch', () => app.ui.getRouter().getState().name === 'SettingsSearch', 5000);
      await pause(500);
      expect(app.there('found-pref:address_email_suffixes')).assertTrue();
      expect(await present(await driver.findComponent(INPUT), 'the field').getText()).assertEqual('邮箱后缀');
      // the list is wanted, not the keyboard
      expect(await present(await driver.findComponent(ON.id('search-field')), 'the field').isFocused()).assertFalse();
      // the nine keys are off: the row that shows them
      await type(driver, '连按选字母');
      AppStorage.setOrCreate(LIT_KEY, '');
      await tap('found-pref:t9_multi_tap');
      await reach('lit().length > 0', () => lit().length > 0, 9000);
      expect(lit()).assertEqual('settings-pinyin-keyboard');
    }));

    // @Uat("ST-681")
    it('theTwoWaysIntoTheAuxCodeAreFound', 0, async () => harnessCase('SearchHarness/theTwoWaysIntoTheAuxCodeAreFound', async () => {
      const app = await App.open([['engine/AuxCode', 'Hexing']]);
      const seen: string[] = [];
      for (const words of ['候选栏显示', '双拼直接接着打']) {
        seen.push(await app.opened(new SettingsFinder(false, 'MEDIUM', false).find(words, ['engine-pinyin'])[0]));
      }
      expect(seen.join(' ')).assertEqual('settings-engine/AuxCodeButton settings-engine/AuxCodeDirect');
    }));

    // @Uat("ST-156")
    it('thePackIsOnTheFirstPage', 0, async () => harnessCase('SearchHarness/thePackIsOnTheFirstPage', async () => {
      const app = await App.open([]);
      const f = present(new SettingsFinder(false, 'MEDIUM', false).all().find((x: FoundSetting) => x.page === 'Packs'), 'the pack');
      const router = app.ui.getRouter();
      await router.pushUrl({ url: 'pages/Settings' });
      await router.pushUrl({ url: 'pages/SettingsSearch' });
      await pause(800);
      AppStorage.setOrCreate(LIT_KEY, '');
      router.back({ url: pageUrl(f), params: askOf(f, Date.now()) });
      await reach('lit().length > 0', () => lit().length > 0, 8000);
      expect(`${lit()} ${router.getState().name} ${router.getLength()}`).assertEqual('pack-state Index 1');
    }));

    // brought up over the search by the keyboard, and left again
    it('thePackIsFoundWithTheFirstPageGone', 0, async () => harnessCase('SearchHarness/thePackIsFoundWithTheFirstPageGone', async () => {
      const app = await App.open([]);
      const driver = Driver.create();
      const router = app.ui.getRouter();
      await router.pushUrl({ url: 'pages/SettingsSearch' });
      await pause(800);
      await router.pushUrl({ url: 'pages/Index' }, routing.RouterMode.Single);
      await pause(800);
      router.back();
      await reach('the search', () => router.getState().name === 'SettingsSearch', 5000);
      await pause(500);
      await type(driver, '文字包');
      await reach('the pack', () => app.there('found-page:Packs'), 5000);
      AppStorage.setOrCreate(LIT_KEY, '');
      await present(await driver.findComponent(ON.id('found-page:Packs')), 'the result').click();
      await reach('the first page', () => router.getState().name === 'Index', 5000);
      await reach('its row lit', () => lit() === 'pack-state', 8000);
      for (const row of ['pack_download_GitHub', 'pack_download_Share123']) {
        const f = present(new SettingsFinder(false, 'MEDIUM', false).all().find((x: FoundSetting) => x.row === row), row);
        AppStorage.setOrCreate(LIT_KEY, '');
        await router.pushUrl({ url: 'pages/SettingsSearch' });
        await pause(600);
        router.back({ url: pageUrl(f), params: askOf(f, Date.now()) });
        await reach(row, () => lit() === rowId(f.page, row), 8000);
      }
    }));

    it('aPageOverTheRowsEndsTheLook', 0, async () => harnessCase('SearchHarness/aPageOverTheRowsEndsTheLook', async () => {
      const app = await App.open([]);
      const router = app.ui.getRouter();
      const f = present(new SettingsFinder(false, 'MEDIUM', false).all().find((x: FoundSetting) => x.row === 'address_email_suffixes'), 'the row');
      AppStorage.setOrCreate(LIT_KEY, '');
      await router.pushUrl({ url: pageUrl(f), params: askOf(f, Date.now()) });
      await pause(100);
      await router.pushUrl({ url: 'pages/About' });
      await pause(2500);
      expect(lit()).assertEqual('');
      router.back();
      await pause(600);
      router.back();
      await pause(600);
      await router.pushUrl({ url: pageUrl(f), params: askOf(f, Date.now()) });
      await reach('lit', () => lit().length > 0, 8000);
      // the light is over every page
      await router.pushUrl({ url: 'pages/About' });
      await pause(150);
      expect(app.ui.getFrameNodeById('search-lit') === null).assertTrue();
      // the search left before its field has the focus: thrown there, it would end the app
      await router.pushUrl({ url: 'pages/SettingsSearch' });
      router.back();
      await pause(800);
    }));

    it('theRowOfThePageOnTopIsLit', 0, async () => harnessCase('SearchHarness/theRowOfThePageOnTopIsLit', async () => {
      const app = await App.open([]);
      const router = app.ui.getRouter();
      const f = present(new SettingsFinder(false, 'MEDIUM', false).all().find((x: FoundSetting) => x.row === 'address_email_suffixes'), 'the row');
      await router.pushUrl({ url: pageUrl(f) });
      await pause(800);
      const under = ['addresses-email', 'row-addresses-email'].map((id: string) => app.ui.getFrameNodeById(id)?.getUniqueId() ?? -2);
      expect(Math.max(...under) > 0).assertTrue();
      await router.pushUrl({ url: 'pages/SettingsSearch' });
      await pause(600);
      AppStorage.setOrCreate(LIT_KEY, '');
      await router.pushUrl({ url: pageUrl(f), params: askOf(f, Date.now()) });
      await reach('lit', () => lit().length > 0, 8000);
      expect(lit()).assertEqual('addresses-email');
      expect(under.includes(SearchAim.litNode)).assertFalse();
    }));

    // @Uat("ST-157")
    it('aCommandSaysHowAKeyIsGivenIt', 0, async () => harnessCase('SearchHarness/aCommandSaysHowAKeyIsGivenIt', async () => {
      const app = await App.open([]);
      const f = present(new SettingsFinder(false, 'MEDIUM', false).all().find((x: FoundSetting) => x.id.startsWith('cmd:')), 'a command');
      expect(f.hint.length > 0).assertTrue();
      const router = app.ui.getRouter();
      await router.pushUrl({ url: pageUrl(f), params: askOf(f, Date.now()) });
      await reach('app.there(swipes-search-hint)', () => app.there('swipes-search-hint'), 8000);
      await pause(500);
      const got: Component = present(await Driver.create().findComponent(ON.id('swipes-search-got-it')), '知道了');
      await got.click();
      await reach('!app.there(swipes-search-hint)', () => !app.there('swipes-search-hint'), 5000);
    }));
  });
}
