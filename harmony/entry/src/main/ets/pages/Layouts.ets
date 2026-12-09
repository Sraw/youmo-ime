// 布局, as Android's LayoutListFragment: a tap previews a layout and offers where to use it; a long press has 信息, 导出,
// 删除; ＋ imports one or opens the web layout maker. The keyboard reads the one chosen at the next field.
import { common } from '@kit.AbilityKit';
import { util } from '@kit.ArkTS';
import { fileIo, picker } from '@kit.CoreFileKit';
import { promptAction } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { builtInLayout, checkLayout, LayoutCell, LayoutReport, readLayout, SceneLayout, SceneTheme, UserLayout } from 'libyoumo_ohos.so';
import { SystemThemes, ThemeShelf } from '../common/DrawnTheme';
import {
  afterDelete, afterSave, afterTicks, builtInUsedSaid, deleteAsked, goingBack, LAYOUTS_GEN, LayoutEntry, layoutExportName, layoutFile,
  layoutOf, layoutsIn, LayoutWrite, listedUnder, MAX_LAYOUTS, panelDraws, panelLayout, panelName, panelPut, replacedSaid, slotNames,
  SLOTS, unreadSaid, usable, usedBy, usedSaid
} from '../common/Layouts';
import { confirmSaid, findingSaid, infoSaid, refusedSaid } from '../common/LayoutTexts';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import { nextId } from '../common/WordFiles';
import { LayoutPreview, LayoutThumbnail } from '../ime/scene/LayoutPreview';
import { IconData } from '../ime/scene/ScenePainter';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const GREY = '#57606A';
const BLUE = '#0969DA';
const MAKER = 'https://sraw.github.io/youmo-ime/theme-maker/layout/';
const MAX_BYTES = 64 * 1024;
// the app's boards this keyboard has, by family
const BUILT_IN: string[] = ['qwerty', 'k18', 'k14', 'nine', 'number', 'symbols'];

// a card: [entry] undefined for the app's, [scene] where it does not read
class Card {
  readonly id: string;
  readonly name: string;
  // '' for letters and nine keys, else the panel it is listed under
  readonly panel: string;
  readonly family: string;
  readonly entry: LayoutEntry | undefined;
  readonly scene: SceneLayout | undefined;
  readonly cells: LayoutCell[];
  readonly used: string;

  constructor(id: string, name: string, panel: string, entry: LayoutEntry | undefined, layout: UserLayout | undefined,
    scene: SceneLayout | undefined, used: string) {
    this.id = id;
    this.name = name;
    this.panel = panel;
    this.family = layout?.family ?? '';
    this.entry = entry;
    this.scene = scene;
    this.cells = layout?.cells ?? [];
    this.used = used;
  }

  get key(): string {
    return `${this.entry === undefined ? 'app' : 'own'} ${this.id}`;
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
  layout?: UserLayout;
  scene?: SceneLayout;
  slots: string[];
  ok: string;
  no: string;
  then: () => void;
}

@Entry
@ComponentV2
struct LayoutsPage {
  private store: SettingsStore | undefined = undefined;
  private s: Settings = new Settings();
  private all: LayoutEntry[] = [];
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

  // the settings and files as they are now; false where either does not read, and nothing is then written
  private load(): boolean {
    const store = this.store;
    if (store === undefined) {
      return false;
    }
    this.s = store.read();
    try {
      this.all = layoutsIn(store.dataFiles, readLayout);
      this.unread = this.s.appOk ? '' : '没能读出设置，这里先不能改，免得盖掉原来的。稍后重新打开这一页。';
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'layouts: %{public}s', (e as Error).message);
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
    BUILT_IN.forEach((id: string) => {
      const text = builtInLayout(id);
      const l = text === null ? null : readLayout(text);
      if (text !== null && l !== null) {
        const panel = id === 'number' || id === 'symbols' ? id : '';
        out.push(new Card(id, l.name, panel, undefined, l, l.family === 'grouped' ? SceneLayout.user(text) : new SceneLayout(text, {}),
          panel.length > 0 ? builtInUsedSaid(this.s, panel, this.all) : ''));
      }
    });
    return out.concat(this.all.map((e: LayoutEntry) => new Card(e.id, e.layout === undefined ? `${e.name}（读不出）` : e.name,
      listedUnder(this.s, e), e, e.layout, e.layout === undefined ? undefined : SceneLayout.user(e.text), usedSaid(this.s, e))));
  }

  // into the settings in order, then the page as they are
  private putAll(writes: LayoutWrite[]): void {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    Promise.all(writes.map((w: LayoutWrite) => store.put(w[0], w[1]))).catch((e: Error) => this.failed('没能保存', e));
    this.load();
  }

  // a file changed: the keyboard reads the layouts again
  private changed(): LayoutWrite {
    return [LAYOUTS_GEN, nextId(this.s.layoutsGen, Date.now())];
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
        await this.context().openLink(MAKER);
      }
    } catch (e) {
      // the menu closed throws too
      hilog.info(DOMAIN, TAG, 'layouts: %{public}s', (e as Error).message);
    }
  }

  // the picked file's text; undefined where refused, which is said
  private textOf(uri: string): string | undefined {
    const file = fileIo.openSync(uri, fileIo.OpenMode.READ_ONLY);
    try {
      // one byte more tells a bigger one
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
      if (n > MAX_BYTES) {
        this.tell('文件超过 64 KB，布局不会这么大');
        return undefined;
      }
      try {
        return util.TextDecoder.create('utf-8', { fatal: true }).decodeToString(bytes.slice(0, n));
      } catch (e) {
        this.tell('这个文件不是布局（不是 UTF-8 文本）');
        return undefined;
      }
    } finally {
      fileIo.closeSync(file);
    }
  }

  private async importFile(): Promise<void> {
    if (this.busy || !this.load()) {
      return;
    }
    this.busy = true;
    try {
      // .layout has no type of its own: every file is shown, the content decides
      const uris = await new picker.DocumentViewPicker(this.context()).select({ maxSelectNumber: 1 });
      const text = uris.length === 0 ? undefined : this.textOf(uris[0]);
      if (text === undefined) {
        return;
      }
      const report = await checkLayout(text, this.themeText, this.dark, true);
      const l = report.errors.length === 0 ? readLayout(text) : null;
      if (l === null) {
        this.show({ title: '这个布局导入不了', text: refusedSaid(report), slots: [], ok: '确定', no: '', then: () => {} });
        return;
      }
      const old = this.all.find((e: LayoutEntry) => e.id === l.id);
      if (old === undefined && this.all.length >= MAX_LAYOUTS) {
        this.tell(`已经有 ${MAX_LAYOUTS} 个自己的布局，先删掉一个再导入`);
        return;
      }
      this.show({
        title: `导入布局 ${l.name}？`,
        text: confirmSaid(l, report, old === undefined ? undefined : old.layout ?? old.id, replacedSaid(this.s, l)),
        layout: l, scene: SceneLayout.user(text), slots: [], ok: '导入', no: '取消', then: () => this.save(l, text)
      });
    } catch (e) {
      this.failed('没能导入', e as Error);
    } finally {
      this.busy = false;
    }
  }

  private save(l: UserLayout, text: string): void {
    if (this.store === undefined || !this.load()) {
      this.toast('没能读出设置，这次没导入，稍后再试');
      return;
    }
    const anew = !this.all.some((e: LayoutEntry) => e.id === l.id);
    const users = SLOTS.filter((s: string) => layoutOf(this.s, s) === l.id && !goingBack(this.s, l.id, l).includes(s));
    try {
      this.store.dataFiles.write(layoutFile(l.id), text);
    } catch (e) {
      this.failed('没能导入', e as Error);
      return;
    }
    this.putAll([this.changed()].concat(afterSave(this.s, l, anew)));
    this.picked = `own ${l.id}`;
    this.toast(anew ? `已导入 ${l.name}` : users.length === 0 ? `已更新 ${l.name}` : `已更新 ${l.name}，${slotNames(users)} 照常用它`);
    this.askUse(l, true);
  }

  // [ask]: just imported, asked only where it is not on yet, none ticked
  private askUse(l: UserLayout, ask: boolean): void {
    if (l.family === 'number' || l.family === 'symbols') {
      if (panelLayout(this.s, l.family) !== l.id) {
        this.ask(`现在就用作${panelName(l.family)}吗？`, '用', '先不用', () => this.usePanel(l.family, l.id, l.name));
      }
      return;
    }
    const on = usedBy(this.s, l.id, l);
    const can = SLOTS.filter((s: string) => usable(this.s, s, l));
    const slots = can.filter((s: string) => !ask || !on.includes(s));
    if (slots.length === 0) {
      if (can.length === 0 && !ask) {
        this.toast(`没有输入法能用「${l.name}」`);
      }
      return;
    }
    const done = (ticked: string[]): void => {
      if (this.load()) {
        this.putAll(afterTicks(this.s, l, slots, ticked, ask));
      }
    };
    if (ask && slots.length === 1) {
      this.ask(`现在就用在 ${slotNames(slots)} 上吗？`, '用', '先不用', () => done(slots));
      return;
    }
    this.show({
      title: ask ? '现在就用在' : `「${l.name}」用在`, text: '', slots: slots, ok: '确定', no: ask ? '先不用' : '取消', then: () => done(this.ticked)
    });
    this.ticked = ask ? [] : on;
  }

  // [id] '' is the app's
  private usePanel(panel: string, id: string, name: string): void {
    if (!this.load()) {
      return;
    }
    const entry = this.all.find((e: LayoutEntry) => e.id === id);
    const l = entry?.layout;
    if (id.length > 0 && !panelDraws(panel, l)) {
      this.toast(l === undefined ? unreadSaid(entry) : this.refusal(l));
      return;
    }
    this.putAll([panelPut(panel, id)]);
    this.toast(`${panelName(panel)}现在用「${name}」`);
  }

  private refusal(l: UserLayout): string {
    return `这个版本读不了「${l.name}」：${l.problems.length > 0 ? findingSaid(l.problems[0]) : ''}`;
  }

  private use(c: Card): void {
    const l = c.entry?.layout;
    if (c.panel.length > 0) {
      this.usePanel(c.panel, c.entry?.id ?? '', c.name);
    } else if (l !== undefined) {
      if (l.problems.length > 0) {
        this.toast(this.refusal(l));
      } else {
        this.askUse(l, false);
      }
    }
  }

  private async actions(c: Card): Promise<void> {
    const entry = c.entry;
    if (entry === undefined) {
      return;
    }
    const items = entry.layout === undefined ? ['信息', '删除'] : ['信息', '导出', '删除'];
    let what = '';
    try {
      const picked = await this.getUIContext().getPromptAction().showActionMenu({
        title: c.name,
        buttons: items.map((t: string) => { const b: promptAction.Button = { text: t, color: t === '删除' ? '#CF222E' : BLUE }; return b; }) as [promptAction.Button]
      });
      what = items[picked.index] ?? '';
    } catch (e) {
      return;
    }
    try {
      if (what === '信息') {
        await this.info(entry);
      } else if (what === '导出') {
        await this.exportFile(entry);
      } else if (what === '删除') {
        this.ask(deleteAsked(this.s, entry), '删除', '取消', () => this.remove(entry));
      }
    } catch (e) {
      this.failed(`没能${what === '导出' ? '导出' : '打开'}`, e as Error);
    }
  }

  private async info(entry: LayoutEntry): Promise<void> {
    const l = entry.layout;
    if (l === undefined) {
      this.show({ title: entry.id, text: unreadSaid(entry), slots: [], ok: '确定', no: '', then: () => {} });
      return;
    }
    const report: LayoutReport = await checkLayout(entry.text, this.themeText, this.dark, false);
    this.show({ title: l.name, text: infoSaid(l, report), layout: l, scene: SceneLayout.user(entry.text), slots: [], ok: '确定', no: '', then: () => {} });
  }

  private async exportFile(entry: LayoutEntry): Promise<void> {
    const uris = await new picker.DocumentViewPicker(this.context()).save({ newFileNames: [layoutExportName(entry.name)] });
    if (uris.length === 0) {
      return;
    }
    const file = fileIo.openSync(uris[0], fileIo.OpenMode.WRITE_ONLY | fileIo.OpenMode.TRUNC);
    try {
      fileIo.writeSync(file.fd, entry.text);
    } finally {
      fileIo.closeSync(file);
    }
    this.toast('已导出');
  }

  private remove(entry: LayoutEntry): void {
    if (this.store === undefined || !this.load()) {
      return;
    }
    try {
      this.store.dataFiles.remove(layoutFile(entry.id));
    } catch (e) {
      this.failed(`${entry.name} 没有删掉`, e as Error);
      return;
    }
    this.putAll([this.changed()].concat(afterDelete(this.s, entry.id, entry.layout)));
  }

  private shown(): Card | undefined {
    return this.cards.find((c: Card) => c.key === this.picked);
  }

  // what the card previewed can be used for; '' for none
  private action(): string {
    const c = this.shown();
    if (c === undefined || this.unread.length > 0 || (c.entry !== undefined && c.entry.layout === undefined)) {
      return '';
    }
    return c.panel.length > 0 ? `${panelName(c.panel)}用这个` : c.entry !== undefined ? '用在…' : '';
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
        this.preview(sheet.scene, sheet.layout?.family ?? '')
        if (sheet.text.length > 0) {
          Text(sheet.text).fontSize(15).copyOption(CopyOptions.LocalDevice).id('layout-sheet-text')
        }
        ForEach(sheet.slots, (slot: string) => {
          Row({ space: 8 }) {
            Checkbox({ name: slot }).select(this.ticked.includes(slot)).onChange((on: boolean) => {
              this.ticked = this.ticked.filter((s: string) => s !== slot).concat(on ? [slot] : []);
            }).id(`layout-slot-${slot}`)
            Text(slotNames([slot])).fontSize(16)
          }
        }, (slot: string) => slot)
        Row({ space: 12 }) {
          Blank()
          if (sheet.no.length > 0) {
            Button(sheet.no).backgroundColor(GREY).onClick(() => this.sheet = undefined).id('layout-sheet-no')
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
      .border({ width: 2, color: c.key === this.picked ? BLUE : '#D0D7DE', radius: 6 })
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
    .id(`layout-${c.entry === undefined ? 'app' : 'own'}-${c.id}`)
  }

  build() {
    Stack({ alignContent: Alignment.BottomEnd }) {
      Column() {
        Text('布局').fontSize(28).fontWeight(FontWeight.Bold)
        Text('点一个看样子、选用在哪里；长按自己的布局可以看信息、导出、删除。改动在下次打开键盘时生效。')
          .fontSize(13)
          .fontColor(GREY)
          .margin({ top: 4, bottom: 8 })
        if (this.unread.length > 0) {
          Text(this.unread).fontSize(13).fontColor('#CF222E').backgroundColor('#FFEBE9').padding(8).borderRadius(6).id('layouts-unread')
        }
        if (this.store !== undefined && !this.store.shared) {
          Text('这个安装包没有应用数据组，键盘看不到这里的布局。')
            .fontSize(13)
            .fontColor('#9A6700')
            .backgroundColor('#FFF8C5')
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
                }, (c: Card) => `${c.key} ${c.name} ${c.used} ${c.entry?.text.length ?? 0} ${c.key === this.picked}`)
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
    .height('100%')
  }
}
