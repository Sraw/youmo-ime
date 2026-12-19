// 布局, as Android's LayoutListFragment: a tap previews a layout and offers where to use it; a long press has 信息, 导出,
// 删除; ＋ imports one or opens the web layout maker. The keyboard reads the one chosen at the next field. What may be used
// where, what is stored and what is said are the engine's library's (LayoutPage, as iOS's page has them).
import { common } from '@kit.AbilityKit';
import { util } from '@kit.ArkTS';
import { fileIo, picker } from '@kit.CoreFileKit';
import { promptAction } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  builtInLayout, LayoutCard, LayoutCell, LayoutChange, LayoutPage, LayoutPut, LayoutSlot, readLayout, SceneLayout, SceneTheme
} from 'libyoumo_ohos.so';
import { SystemThemes, ThemeShelf } from '../common/DrawnTheme';
import {
  ENGLISH_KEYBOARD, ENGLISH_LAYOUT, LAYOUTS_GEN, LAYOUTS_OFFERED, layoutFile, NUMBER_LAYOUT, PINYIN_KEYBOARD, PINYIN_LAYOUT,
  SHUANGPIN_KEYBOARD, SHUANGPIN_LAYOUT, sweepLayouts, SYMBOLS_LAYOUT
} from '../common/Layouts';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import { openWeb } from '../common/WebLinks';
import { nextId } from '../common/WordFiles';
import { LayoutPreview, LayoutThumbnail } from '../ime/scene/LayoutPreview';
import { IconData } from '../ime/scene/ScenePainter';
import { BLUE, DANGER_FILL, GREY, HINT_FILL, HINT_TEXT, INSETS, LINE, MAX_WIDTH, PageBar, RED } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const MAKER = 'https://sraw.github.io/youmo-ime/theme-maker/layout/';
// pack_layouts::MAX_BYTES: one byte more read tells the engine's page a bigger one
const MAX_BYTES = 64 * 1024;
// the app's boards this keyboard has that the engine's page does not list (iOS has none of them)
const MORE_BUILT_IN: string[] = ['k18', 'k14'];

// a card as the engine's page made it, with what draws it: [scene] undefined where it is not drawn
class Card {
  readonly id: string;
  readonly name: string;
  readonly own: boolean;
  // '' for letters and nine keys, else the panel it is listed under
  readonly panel: string;
  readonly used: string;
  // its button's words, '' for none
  readonly action: string;
  readonly cells: LayoutCell[];
  // its file's, where drawn: a file changed under the same name is another card
  readonly size: number;
  readonly family: string;
  readonly scene: SceneLayout | undefined;

  constructor(c: LayoutCard, family: string, scene: SceneLayout | undefined) {
    this.id = c.id;
    this.name = c.name;
    this.own = c.own;
    this.panel = c.panel;
    this.used = c.used;
    this.action = c.action;
    this.cells = c.cells;
    this.size = c.text?.length ?? 0;
    this.family = family;
    this.scene = scene;
  }

  get key(): string {
    return `${this.own ? 'own' : 'app'} ${this.id}`;
  }
}

interface Section {
  title: string;
  panel: string;
}

const SECTIONS: Section[] = [{ title: '字母键盘', panel: '' }, { title: '数字键盘', panel: 'number' }, { title: '符号面板', panel: 'symbols' }];

// over the page: a layout's preview with what is said of it, or 用在…'s ticks ([slots])
interface Sheet {
  title: string;
  text: string;
  family: string;
  scene?: SceneLayout;
  slots: LayoutSlot[];
  ok: string;
  no: string;
  then: () => void;
}

// the drawing of a layout's text: its family and its scene; none where it does not read
function drawn(text: string | null | undefined, app: boolean): [string, SceneLayout | undefined] {
  const l = text === null || text === undefined ? null : readLayout(text);
  if (text === null || text === undefined || l === null) {
    return ['', undefined];
  }
  return [l.family, app && l.family !== 'grouped' ? new SceneLayout(text, {}) : SceneLayout.user(text)];
}

@Entry
@ComponentV2
struct LayoutsPage {
  private store: SettingsStore | undefined = undefined;
  private s: Settings = new Settings();
  // the files and settings as they were last read
  private page: LayoutPage | undefined = undefined;
  private themeText: string = '';
  private icons: Map<string, IconData> = new Map();
  @Local dark: boolean = false;
  @Local theme: SceneTheme | undefined = undefined;
  @Local cards: Card[] = [];
  @Local picked: string = 'app qwerty';
  // why none is shown nor changed
  @Local unread: string = '';
  @Local busy: boolean = false;
  @Local sheet: Sheet | undefined = undefined;
  @Local ticked: string[] = [];

  aboutToAppear(): void {
    const context = this.context();
    this.store = SettingsStore.of(context, Writer.APP);
    this.s = this.store.read();
    const store = this.store;
    const systemDark = context.config.colorMode === 0;
    const drawn = new ThemeShelf(new SystemThemes(() => store), false).of(this.s, systemDark);
    const text = (path: string): string =>
      util.TextDecoder.create('utf-8').decodeToString(context.resourceManager.getRawFileContentSync(`scene/${path}`));
    try {
      const raw = JSON.parse(text('youmo-engine-icons.json')) as Record<string, IconData>;
      Object.keys(raw).forEach((k: string) => this.icons.set(k, raw[k]));
      const own = drawn.dir.length > 0;
      this.themeText = own ? fileIo.readTextSync(`${drawn.dir}/theme.xml`) : text(`${drawn.name}.xml`);
      this.dark = drawn.dark;
      this.theme = new SceneTheme(this.themeText, drawn.dark, {}, {}, own ? drawn.dir : undefined);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'layouts: %{public}s', (e as Error).message);
    }
  }

  onPageShow(): void {
    this.load();
  }

  onBackPress(): boolean {
    if (this.sheet !== undefined) {
      this.sheet = undefined;
      return true;
    }
    return false;
  }

  private context(): common.UIAbilityContext {
    return this.getUIContext().getHostContext() as common.UIAbilityContext;
  }

  private toast(message: string): void {
    try {
      this.getUIContext().getPromptAction().showToast({ message: message });
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'toast: %{public}s', (e as Error).message);
    }
  }

  private failed(what: string, e: Error): void {
    hilog.error(DOMAIN, TAG, 'layouts: %{public}s', e.message);
    this.toast(`${what}：${e.message}`);
  }

  // the page's keys as stored, those not set left out
  private stored(): Record<string, string> {
    const s = this.s;
    const all: Record<string, string> = {};
    const set: string[][] = [
      [PINYIN_KEYBOARD, s.pinyinKeyboard], [SHUANGPIN_KEYBOARD, s.shuangpinKeyboard], [ENGLISH_KEYBOARD, s.englishKeyboard],
      [PINYIN_LAYOUT, s.pinyinLayout], [SHUANGPIN_LAYOUT, s.shuangpinLayout], [ENGLISH_LAYOUT, s.englishLayout],
      [LAYOUTS_OFFERED, s.layoutsOffered], [NUMBER_LAYOUT, s.numberLayout], [SYMBOLS_LAYOUT, s.symbolsLayout]
    ];
    set.filter((kv: string[]) => kv[1].length > 0).forEach((kv: string[]) => all[kv[0]] = kv[1]);
    return all;
  }

  // the settings and files as they are now; false where either does not read, and nothing is then written
  private load(): boolean {
    const store = this.store;
    if (store === undefined) {
      return false;
    }
    this.s = store.read();
    try {
      // a save of this page's own may be writing its file now
      if (!this.busy) {
        sweepLayouts(store.dataFiles);
      }
      this.page = new LayoutPage(store.dataFiles.home(), this.stored(), this.s.scheme);
      this.unread = this.s.appOk ? '' : '没能读出设置，这里先不能改，免得盖掉原来的。稍后重新打开这一页。';
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'layouts: %{public}s', (e as Error).message);
      this.page = undefined;
      this.unread = '没能读出布局，这里先不能改。稍后重新打开这一页。';
    }
    this.cards = this.cardsNow();
    if (!this.cards.some((c: Card) => c.key === this.picked)) {
      this.picked = 'app qwerty';
    }
    return this.unread.length === 0;
  }

  private cardsNow(): Card[] {
    const out: Card[] = [];
    (this.page?.cards() ?? []).forEach((c: LayoutCard) => {
      const d = drawn(c.own ? c.text : builtInLayout(c.id), !c.own);
      out.push(new Card(c, d[0], d[1]));
      // after the full keyboard, as before
      if (c.id === 'qwerty' && !c.own) {
        MORE_BUILT_IN.forEach((id: string) => {
          const text = builtInLayout(id);
          const l = text === null ? null : readLayout(text);
          if (l !== null) {
            const card: LayoutCard = { id: id, name: l.name, own: false, panel: '', used: '', action: '', cells: l.cells };
            const more = drawn(text, true);
            out.push(new Card(card, more[0], more[1]));
          }
        });
      }
    });
    return out;
  }

  // into the settings in order, then the page as they are
  private putAll(puts: LayoutPut[], files: boolean): void {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    // a file changed: the keyboard reads the layouts again
    const gen: Promise<void>[] = files ? [store.put(LAYOUTS_GEN, nextId(this.s.layoutsGen, Date.now()))] : [];
    Promise.all(gen.concat(puts.map((p: LayoutPut) => store.put(p.key, p.value)))).catch((e: Error) => this.failed('没能保存', e));
    this.load();
  }

  private show(sheet: Sheet): void {
    this.ticked = [];
    this.sheet = sheet;
  }

  private ask(message: string, yes: string, no: string, then: () => void): void {
    this.getUIContext().showAlertDialog({
      message: message,
      primaryButton: { value: no, action: () => {} },
      secondaryButton: { value: yes, action: then }
    });
  }

  private tell(message: string): void {
    this.getUIContext().showAlertDialog({ title: '导入错误', message: message, confirm: { value: '确定', action: () => {} } });
  }

  private async add(): Promise<void> {
    try {
      const what = await this.getUIContext().getPromptAction().showActionMenu({
        title: '新增布局', buttons: [{ text: '导入布局文件', color: BLUE }, { text: '在网页上做布局（做好后回到这里导入）', color: BLUE }]
      });
      if (what.index === 0) {
        await this.importFile();
      } else if (what.index === 1) {
        openWeb(this.getUIContext(), MAKER);
      }
    } catch (e) {
      // the menu closed throws too
      hilog.info(DOMAIN, TAG, 'layouts: %{public}s', (e as Error).message);
    }
  }

  // the picked file's first bytes, one more than a layout may have: the engine's page says what is wrong with them
  private bytesOf(uri: string): Uint8Array {
    const file = fileIo.openSync(uri, fileIo.OpenMode.READ_ONLY);
    try {
      const bytes = new Uint8Array(MAX_BYTES + 1);
      let n = 0;
      while (n <= MAX_BYTES) {
        const part = new ArrayBuffer(MAX_BYTES + 1 - n);
        const read = fileIo.readSync(file.fd, part);
        if (read <= 0) {
          break;
        }
        bytes.set(new Uint8Array(part, 0, read), n);
        n += read;
      }
      return bytes.slice(0, n);
    } finally {
      fileIo.closeSync(file);
    }
  }

  private async importFile(): Promise<void> {
    if (this.busy || !this.load()) {
      return;
    }
    const page = this.page;
    if (page === undefined) {
      return;
    }
    this.busy = true;
    try {
      // .layout has no type of its own: every file is shown, the content decides
      const uris = await new picker.DocumentViewPicker(this.context()).select({ maxSelectNumber: 1 });
      if (uris.length === 0) {
        return;
      }
      const bytes = this.bytesOf(uris[0]);
      const opened = await page.open(bytes, this.themeText.length > 0 ? this.themeText : null, this.dark);
      if (opened.id.length === 0) {
        if (opened.title === '导入错误') {
          this.tell(opened.said);
        } else {
          this.show({ title: opened.title, text: opened.said, family: '', slots: [], ok: '确定', no: '', then: () => {} });
        }
        return;
      }
      // taken by the engine's page: UTF-8 text
      const d = drawn(util.TextDecoder.create('utf-8').decodeToString(bytes), false);
      this.show({
        title: opened.title, text: opened.said, family: d[0], scene: d[1], slots: [], ok: '导入', no: '取消',
        then: () => {
          this.save(bytes, opened.id);
        }
      });
    } catch (e) {
      this.failed('没能导入', e as Error);
    } finally {
      this.busy = false;
    }
  }

  // judged again by the files and settings as they are now
  private async save(bytes: Uint8Array, id: string): Promise<void> {
    const page = this.store === undefined || !this.load() ? undefined : this.page;
    if (page === undefined) {
      this.toast('没能读出设置，这次没导入，稍后再试');
      return;
    }
    this.busy = true;
    let change: LayoutChange;
    try {
      change = await page.save(bytes);
    } catch (e) {
      this.failed('没能导入', e as Error);
      return;
    } finally {
      this.busy = false;
    }
    this.putAll(change.puts, true);
    this.picked = `own ${id}`;
    this.toast(change.said);
    this.askUse(id, true);
  }

  // [imported]: just now, asked only where it is not on yet, none ticked
  private askUse(id: string, imported: boolean): void {
    const page = this.page;
    if (page === undefined) {
      return;
    }
    const ask = page.ask(id, imported);
    if (ask.panel.length > 0) {
      this.ask(ask.title, '用', '先不用', () => this.usePanel(ask.panel, id));
      return;
    }
    if (ask.slots.length === 0) {
      // after an import: only what is asked, its own toast said
      if (!imported && ask.title.length > 0) {
        this.toast(ask.title);
      }
      return;
    }
    const asked = ask.slots.map((s: LayoutSlot) => s.id);
    const done = (ticked: string[]): void => {
      if (this.load() && this.page !== undefined) {
        this.putAll(this.page.ticked(id, asked, ticked, imported), false);
      }
    };
    if (ask.one) {
      this.ask(ask.title, '用', '先不用', () => done(asked));
      return;
    }
    this.show({
      title: ask.title, text: '', family: '', slots: ask.slots, ok: '确定', no: imported ? '先不用' : '取消',
      // a copy: the library does not read the state's proxy
      then: () => done(this.ticked.slice())
    });
    this.ticked = ask.slots.filter((s: LayoutSlot) => s.on).map((s: LayoutSlot) => s.id);
  }

  // [id] '' is the app's
  private usePanel(panel: string, id: string): void {
    if (!this.load() || this.page === undefined) {
      return;
    }
    try {
      const change = this.page.usePanel(panel, id);
      if (change.puts.length > 0) {
        this.putAll(change.puts, false);
      }
      this.toast(change.said);
    } catch (e) {
      this.failed('没能保存', e as Error);
    }
  }

  private use(c: Card): void {
    if (c.panel.length > 0) {
      this.usePanel(c.panel, c.own ? c.id : '');
    } else if (c.own) {
      this.askUse(c.id, false);
    }
  }

  private async actions(c: Card): Promise<void> {
    if (!c.own) {
      return;
    }
    // one that reads has its button
    const items = c.action.length === 0 ? ['信息', '删除'] : ['信息', '导出', '删除'];
    let what = '';
    try {
      const picked = await this.getUIContext().getPromptAction().showActionMenu({
        title: c.name,
        buttons: items.map((t: string) => { const b: promptAction.Button = { text: t, color: t === '删除' ? RED : BLUE }; return b; }) as [promptAction.Button]
      });
      what = items[picked.index] ?? '';
    } catch (e) {
      return;
    }
    const page = this.page;
    if (page === undefined) {
      return;
    }
    try {
      if (what === '信息') {
        const info = page.info(c.id);
        this.show({ title: info.title, text: info.said, family: c.family, scene: c.scene, slots: [], ok: '确定', no: '', then: () => {} });
      } else if (what === '导出') {
        await this.exportFile(c, page.exportName(c.id));
      } else if (what === '删除') {
        this.ask(page.deleteAsked(c.id), '删除', '取消', () => this.remove(c));
      }
    } catch (e) {
      this.failed(`没能${what === '导出' ? '导出' : '打开'}`, e as Error);
    }
  }

  // the file as it is, a layout for a newer app's too
  private async exportFile(c: Card, name: string): Promise<void> {
    const text = this.store?.dataFiles.read(layoutFile(c.id));
    if (text === undefined) {
      return;
    }
    const uris = await new picker.DocumentViewPicker(this.context()).save({ newFileNames: [name] });
    if (uris.length === 0) {
      return;
    }
    const file = fileIo.openSync(uris[0], fileIo.OpenMode.WRITE_ONLY | fileIo.OpenMode.TRUNC);
    try {
      fileIo.writeSync(file.fd, text);
    } finally {
      fileIo.closeSync(file);
    }
    this.toast('已导出');
  }

  private remove(c: Card): void {
    if (!this.load() || this.page === undefined) {
      return;
    }
    try {
      this.putAll(this.page.delete(c.id), true);
    } catch (e) {
      this.failed(`${c.name} 没有删掉`, e as Error);
    }
  }

  private shown(): Card | undefined {
    return this.cards.find((c: Card) => c.key === this.picked);
  }

  // what the card previewed can be used for; '' for none
  private action(): string {
    const c = this.shown();
    return c === undefined || this.unread.length > 0 ? '' : c.action;
  }

  @Builder
  preview(scene: SceneLayout | undefined, family: string) {
    if (scene !== undefined && this.theme !== undefined) {
      LayoutPreview({ layout: scene, family: family, theme: this.theme, dark: this.dark, icons: this.icons })
        .width('100%')
        .height(190)
    }
  }

  @Builder
  over(sheet: Sheet) {
    Scroll() {
      Column({ space: 12 }) {
        Text(sheet.title).fontSize(20).fontWeight(FontWeight.Medium).id('layout-sheet-title')
        this.preview(sheet.scene, sheet.family)
        if (sheet.text.length > 0) {
          Text(sheet.text).fontSize(15).copyOption(CopyOptions.LocalDevice).id('layout-sheet-text')
        }
        ForEach(sheet.slots, (slot: LayoutSlot) => {
          Row({ space: 8 }) {
            Checkbox({ name: slot.id }).select(this.ticked.includes(slot.id)).onChange((on: boolean) => {
              this.ticked = this.ticked.filter((s: string) => s !== slot.id).concat(on ? [slot.id] : []);
            }).id(`layout-slot-${slot.id}`)
            Text(slot.name).fontSize(16)
          }
        }, (slot: LayoutSlot) => slot.id)
        Row({ space: 12 }) {
          Blank()
          if (sheet.no.length > 0) {
            Button(sheet.no).buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.sheet = undefined).id('layout-sheet-no')
          }
          Button(sheet.ok).onClick(() => {
            this.sheet = undefined;
            sheet.then();
          }).id('layout-sheet-ok')
        }
        .width('100%')
      }
      .alignItems(HorizontalAlign.Start)
      .padding(24)
      .width('100%')
    }
    .width('100%')
    .height('100%')
    .align(Alignment.Top)
    .backgroundColor($r('sys.color.background_primary'))
  }

  @Builder
  card(c: Card) {
    Column({ space: 2 }) {
      Stack() {
        if (this.theme !== undefined) {
          LayoutThumbnail({ cells: c.cells, colors: this.theme.colors() })
        }
      }
      .width(96)
      .height(72)
      .borderRadius(6)
      .clip(true)
      .border({ width: 2, color: c.key === this.picked ? BLUE : LINE, radius: 6 })
      Text(c.name).fontSize(13).maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
      // a line of its own: every card as high
      Text(c.used).fontSize(11).fontColor(GREY).height(30).maxLines(2).textOverflow({ overflow: TextOverflow.Ellipsis })
    }
    .width(100)
    .margin({ right: 8, bottom: 8 })
    .onClick(() => this.picked = c.key)
    .gesture(LongPressGesture().onAction(() => {
      this.actions(c);
    }))
    .id(`layout-${c.own ? 'own' : 'app'}-${c.id}`)
  }

  build() {
    Column() {
      PageBar({ title: '布局', onBack: () => this.onBackPress() })
      Stack({ alignContent: Alignment.BottomEnd }) {
        Column() {
          Text('点一个看样子、选用在哪里；长按自己的布局可以看信息、导出、删除。改动在下次打开键盘时生效。')
            .fontSize(13)
            .fontColor(GREY)
            .margin({ top: 4, bottom: 8 })
          if (this.unread.length > 0) {
            Text(this.unread).fontSize(13).fontColor(RED).backgroundColor(DANGER_FILL).padding(8).borderRadius(6).id('layouts-unread')
          }
          if (this.store !== undefined && !this.store.shared) {
            Text('读不到和键盘共用的数据目录，键盘看不到这里的布局。')
              .fontSize(13)
              .fontColor(HINT_TEXT)
              .backgroundColor(HINT_FILL)
              .padding(8)
              .borderRadius(6)
              .margin({ bottom: 8 })
              .id('layouts-no-group')
          }
          Column() {
            // not through a builder, which keeps the values it was first given
            if (this.shown()?.scene !== undefined && this.theme !== undefined) {
              LayoutPreview({
                layout: this.shown()?.scene as SceneLayout, family: this.shown()?.family ?? '', theme: this.theme, dark: this.dark, icons: this.icons
              })
            }
          }
          .height(190)
          Row() {
            Text(this.shown()?.name ?? '').fontSize(16).layoutWeight(1).maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
            if (this.action().length > 0) {
              Button(this.action()).onClick(() => {
                const c = this.shown();
                if (c !== undefined) {
                  this.use(c);
                }
              }).id('layouts-use')
            }
          }
          .width('100%')
          .height(52)
          Scroll() {
            Column() {
              ForEach(SECTIONS, (section: Section) => {
                Text(section.title).fontSize(14).fontColor(BLUE).fontWeight(FontWeight.Medium).margin({ top: 8, bottom: 8 })
                Flex({ wrap: FlexWrap.Wrap }) {
                  ForEach(this.cards.filter((c: Card) => c.panel === section.panel), (c: Card) => {
                    this.card(c)
                  }, (c: Card) => `${c.key} ${c.name} ${c.used} ${c.size} ${c.action} ${c.key === this.picked}`)
                }
              }, (section: Section) => section.title)
            }
            .alignItems(HorizontalAlign.Start)
            .padding({ bottom: 96 })
            .width('100%')
          }
          .layoutWeight(1)
          .align(Alignment.Top)
        }
        .alignItems(HorizontalAlign.Start)
        .padding({ left: 24, right: 24, top: 24 })
        .width('100%')
        .height('100%')

        if (this.unread.length === 0) {
          Button('＋').fontSize(28).width(56).height(56).margin(24).enabled(!this.busy).onClick(() => {
            this.add();
          }).id('layouts-add')
        }
        // one at a time, made anew where another takes its place at once
        ForEach(this.sheet === undefined ? [] : [this.sheet], (sheet: Sheet) => {
          this.over(sheet)
        }, (sheet: Sheet) => `${sheet.title} ${sheet.text}`)
      }
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
      // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
      .backgroundColor($r('sys.color.background_primary'))
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
