// 我的双拼方案, as Android's ShuangpinSchemesFragment: every scheme with its keys; the user's own are added, renamed, edited,
// shared and deleted here. What a file says and why it is refused are the engine's library's (scheme_page, as iOS's page has
// them). The keyboard reads the files at its next field.
import { common } from '@kit.AbilityKit';
import { uniformTypeDescriptor as utd } from '@kit.ArkData';
import { fileIo, picker } from '@kit.CoreFileKit';
import { promptAction } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { systemShare } from '@kit.ShareKit';
import {
  schemeAddReady, schemeFileName, SchemeKept, schemeKeep, SchemeKey, schemeLook, SchemeLook, SchemeMap,
  schemeMap, SchemeNamed, schemeReadyMade, schemeRename, SchemeRow, schemeText
} from 'libyoumo_ohos.so';
import { readHead, saveBytes, utf8 } from '../common/Files';
import { SHUANGPIN_SCHEME, storedAs } from '../common/InputMethods';
import { LayoutWrite } from '../common/Layouts';
import { OpenedFiles, SCHEMES_PAGE } from '../common/OpenedFiles';
import { TopPage } from '../common/QuickPhrases';
import { schemeCalled, schemeChosen, schemeRemoved, schemesOf } from '../common/Schemes';
import { Settings, SettingsStore, Writer } from '../common/Settings';
import { BLUE, CARD, GREY, HINT_FILL, HINT_TEXT, INSETS, LINE, MAX_WIDTH, PageBar, RED } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// scheme_file::MOST_BYTES: one byte more read tells the library a bigger one
const MOST_BYTES = 64 * 1024;

class Shown {
  readonly row: SchemeRow;
  readonly map: SchemeMap | null;

  constructor(row: SchemeRow, map: SchemeMap | null) {
    this.row = row;
    this.map = map;
  }

  get key(): string {
    return JSON.stringify(this.row) + JSON.stringify(this.map);
  }
}

interface Answer {
  text: string;
  // true keeps the sheet open: what was typed is wrong
  then: () => boolean;
}

// what covers the page: a scheme before it is imported, a box to type in, or both
interface Sheet {
  title: string;
  // the box's hint; undefined for no box
  typed: string | undefined;
  lines: boolean;
  map: SchemeMap | undefined;
  notes: string[];
  answers: Answer[];
}

@ComponentV2
struct SchemeKeys {
  @Param @Require map: SchemeMap;

  // the finals of the fullest key, a line each: every key is as tall as it asks
  private lines(): number {
    return Math.max(2, ...this.map.rows.map((r: SchemeKey[]) => Math.max(...r.map((k: SchemeKey) => k.finals.split(' ').length))));
  }

  // ten keys to a row, 乱序17's six wider
  private wide(): string {
    return `${92 / Math.max(6, ...this.map.rows.map((r: SchemeKey[]) => r.length))}%`;
  }

  build() {
    Column({ space: 4 }) {
      ForEach(this.map.rows, (row: SchemeKey[]) => {
        Row({ space: 3 }) {
          ForEach(row, (k: SchemeKey) => {
            Column() {
              Text(k.key + (k.initials.length > 0 ? ` ${k.initials}` : '')).fontSize(12).fontWeight(FontWeight.Medium).maxLines(1)
              Text(k.finals.replace(/ /g, '\n')).fontSize(10).minFontSize(7).maxFontSize(10).fontColor(GREY).maxLines(this.lines())
                .maxFontScale(1).textAlign(TextAlign.Center)
            }
            .width(this.wide())
            .height(20 + 12 * this.lines())
            .borderRadius(5)
            .border({ width: 1, color: LINE })
            .accessibilityGroup(true)
            .accessibilityText(`${k.key}，${k.initials}，${k.finals}`)
          }, (k: SchemeKey) => k.key)
        }
        .width('100%')
        .justifyContent(FlexAlign.Center)
      }, (row: SchemeKey[]) => JSON.stringify(row))
      if (this.map.zero.length > 0) {
        Text(`零声母：${this.map.zero}`).fontSize(13).fontColor(GREY).width('100%')
      }
    }
    .width('100%')
  }
}

@Entry
@ComponentV2
struct SchemesPage {
  private store: SettingsStore | undefined = undefined;
  private s: Settings = new Settings();
  @Local shown: Shown[] = [];
  // why nothing here may change
  @Local unread: string = '';
  @Local sheet: Sheet | undefined = undefined;
  @Local wrong: string = '';
  @Local box: string = '';
  // what the box was filled with
  private filled: string = '';
  private busy: boolean = false;

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.context(), Writer.APP);
    const opened = OpenedFiles.take(SCHEMES_PAGE);
    if (opened !== undefined) {
      // the data moved first; one that did not move, the import says
      this.store.migrate().catch(() => {}).then(() => this.importFile(opened));
    }
  }

  onPageShow(): void {
    TopPage.changed = () => this.sheet?.typed !== undefined && this.box !== this.filled;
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
    hilog.error(DOMAIN, TAG, 'schemes: %{public}s', e.message);
    this.toast(`${what}：${e.message}`);
  }

  private load(): void {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    this.s = store.read();
    const dir = store.foundPath('engine');
    this.unread = !this.s.appOk ? '没能读出设置，这里先不能改，免得盖掉原来的。稍后重新打开这一页。' :
      dir === undefined ? '数据目录还没准备好，稍后重新打开这一页。' : store.shared ? '' : '读不到和键盘共用的数据目录，键盘看不到这里的方案。';
    try {
      this.shown = schemesOf(store, this.s.scheme).map((r: SchemeRow) => new Shown(r, schemeMap(dir ?? '', r.stored)));
    } catch (e) {
      this.failed('没能读出方案', e as Error);
    }
  }

  // the directory the keyboard reads, as it is now; undefined where nothing may change
  private dir(): string | undefined {
    this.load();
    if (this.unread.length > 0) {
      this.toast(this.unread);
      return undefined;
    }
    return this.store?.foundPath('engine');
  }

  /** The setting written, or [stored]'s keys changed under it: a keyboard it does not offer goes with it. */
  private use(stored: string): void {
    const store = this.store;
    if (store === undefined || this.dir() === undefined) {
      return;
    }
    const puts: Promise<void>[] = [];
    if (this.s.scheme !== stored) {
      puts.push(store.put(storedAs(SHUANGPIN_SCHEME), stored));
      this.s = store.read();
    }
    try {
      schemeChosen(store, this.s)
        .forEach((w: LayoutWrite) => puts.push(store.put(w[0], w[1])));
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'schemes: %{public}s', (e as Error).message);
    }
    Promise.all(puts).catch((e: Error) => this.failed('没能保存', e));
    this.load();
  }

  // true once done: [then] with the scheme's id and what of its text went unused
  private change(make: (dir: string) => SchemeKept, then: (id: string, notes: string[]) => void): boolean {
    const dir = this.dir();
    if (dir === undefined) {
      return false;
    }
    try {
      const kept = make(dir);
      if (kept.error !== undefined && kept.error !== null) {
        this.wrong = kept.error;
        if (this.sheet === undefined) {
          this.tell('没能保存', kept.error);
        }
        return false;
      }
      this.sheet = undefined;
      this.load();
      then(kept.id, kept.notes);
      return true;
    } catch (e) {
      this.failed('没能保存', e as Error);
      return false;
    }
  }

  // one in use changed under it: its keyboard may not have its keys any more
  private changed(id: string, notes: string[]): void {
    if (this.s.scheme === id) {
      this.use(id);
    }
    if (notes.length > 0) {
      this.tell('已保存', notes.join('\n'));
    }
  }

  private added(id: string): void {
    this.ask(`「${schemeCalled(this.store, id)}」加好了，现在就用？`, '使用', '以后再说', () => this.use(id));
  }

  private ask(message: string, yes: string, no: string, then: () => void): void {
    this.getUIContext().showAlertDialog({
      message: message,
      primaryButton: { value: no, action: () => {} },
      secondaryButton: { value: yes, action: then }
    });
  }

  private tell(title: string, message: string): void {
    this.getUIContext().showAlertDialog({ title: title, message: message, confirm: { value: '确定', action: () => {} } });
  }

  private show(sheet: Sheet, typed: string): void {
    this.box = this.filled = typed;
    this.wrong = '';
    this.sheet = sheet;
  }

  // -1 for none picked
  private async pick(title: string, items: string[]): Promise<number> {
    try {
      const buttons = items.map((t: string) => { const b: promptAction.Button = { text: t, color: t === '删除' ? RED : BLUE }; return b; });
      const picked = await this.getUIContext().getPromptAction().showActionMenu({ title: title, buttons: buttons as [promptAction.Button] });
      return picked.index;
    } catch (e) {
      // the menu closed throws too
      return -1;
    }
  }

  private async add(): Promise<void> {
    const what = await this.pick('添加方案', ['选文件', '粘贴文字', '现成的方案']);
    if (what === 0) {
      await this.importFile();
    } else if (what === 1) {
      this.show({
        title: '粘贴文字', typed: '一行一个，例如 ch=I、iu=Q', lines: true, map: undefined, notes: [],
        answers: [{ text: '下一步', then: () => this.look(utf8(this.box), '') }]
      }, '');
    } else if (what === 2) {
      await this.readyMade();
    }
  }

  private async readyMade(): Promise<void> {
    const dir = this.dir();
    if (dir === undefined) {
      return;
    }
    const all = schemeReadyMade(dir);
    if (all.length === 0) {
      this.toast('都加过了');
      return;
    }
    this.show({
      title: '现成的方案', typed: undefined, lines: false, map: undefined, notes: [],
      answers: all.map((n: SchemeNamed) => {
        const a: Answer = {
          text: n.said, then: () => this.change((d: string) => schemeAddReady(d, n.stored), (id: string) => this.added(id))
        };
        return a;
      })
    }, '');
  }

  // [from]: opened from another app
  private async importFile(from?: string): Promise<void> {
    if (this.busy) {
      return;
    }
    this.busy = true;
    try {
      // .youmosp has no type of its own: every file is shown, the content decides
      const uris = from !== undefined ? [from] :
        await new picker.DocumentViewPicker(this.context()).select({ maxSelectNumber: 1 });
      if (uris.length === 0) {
        return;
      }
      const file = fileIo.openSync(uris[0], fileIo.OpenMode.READ_ONLY);
      let bytes: Uint8Array;
      try {
        bytes = readHead(file.fd, MOST_BYTES + 1);
      } finally {
        fileIo.closeSync(file);
      }
      this.look(bytes, decodeURIComponent(uris[0].split('/').pop() ?? ''));
    } catch (e) {
      this.failed('没能导入', e as Error);
    } finally {
      this.busy = false;
    }
  }

  private look(bytes: Uint8Array, file: string): boolean {
    const dir = this.dir();
    if (dir === undefined) {
      return false;
    }
    let l: SchemeLook;
    try {
      l = schemeLook(dir, bytes, file);
    } catch (e) {
      this.failed('没能导入', e as Error);
      return false;
    }
    if (l.error !== undefined && l.error !== null) {
      this.wrong = l.error;
      if (this.sheet === undefined) {
        this.tell('没有导入', l.error);
      }
      return false;
    }
    const keep = (over: string): boolean => this.change((d: string) => schemeKeep(d, bytes, this.box, over),
      (id: string) => over.length === 0 ? this.added(id) : this.changed(id, []));
    const same = l.sameAs ?? undefined;
    const twin = l.twin ?? undefined;
    let answers: Answer[] = [{ text: '导入', then: () => keep('') }];
    if (twin !== undefined) {
      answers = [{ text: '替换', then: () => keep(twin.stored) }, { text: '另存一份', then: () => keep('') }];
    } else if (same !== undefined) {
      answers = [{
        text: `直接用${schemeCalled(this.store, same.stored)}`, then: () => {
          this.sheet = undefined;
          this.use(same.stored);
          return true;
        }
      }, { text: '仍然导入', then: () => keep('') }];
    }
    const notes = [same?.said, twin?.said].filter((n: string | undefined) => n !== undefined) as string[];
    this.show({ title: '导入这个方案？', typed: '方案名称', lines: false, map: l.map, notes: notes.concat(l.notes), answers: answers }, l.name);
    return true;
  }

  private async actions(r: SchemeRow): Promise<void> {
    const items: string[] = (r.inUse || !r.reads ? [] : ['使用']).concat(!r.own ? [] :
      r.reads ? ['改名', '修改', '分享', '存为文件', '删除'] : ['删除']);
    if (items.length === 0 || this.unread.length > 0) {
      return;
    }
    const what = items[await this.pick(r.name, items)];
    const dir = this.store?.foundPath('engine');
    if (what === undefined || dir === undefined) {
      return;
    }
    if (what === '使用') {
      this.use(r.stored);
    } else if (what === '改名') {
      this.show({
        title: '改名', typed: '方案名称', lines: false, map: undefined, notes: [],
        answers: [{ text: '确定', then: () => this.change((d: string) => schemeRename(d, r.stored, this.box), () => {}) }]
      }, r.name);
    } else if (what === '删除') {
      this.ask(r.inUse ? `删除「${r.name}」？正在用它，删掉后双拼换回小鹤。它学到的顺序留着，以后重新导入还在。` :
        `删除「${r.name}」？它学到的顺序留着，以后重新导入还在。`, '删除', '取消',
        () => { this.change((d: string) => schemeRemoved(d, r, (stored: string) => this.use(stored)), () => {}); });
    } else {
      const text = schemeText(dir, r.stored);
      if (text === null) {
        this.load();
      } else if (what === '修改') {
        this.show({
          title: r.name, typed: '', lines: true, map: undefined, notes: [],
          answers: [{ text: '保存', then: () => this.change((d: string) => schemeKeep(d, utf8(this.box), '', r.stored), (id: string, notes: string[]) => this.changed(id, notes)) }]
        }, text);
      } else if (what === '分享') {
        this.share(r.name, text);
      } else {
        this.saveFile(schemeFileName(dir, r.stored), text);
      }
    }
  }

  // as text: a chat takes it, and 粘贴文字 takes it back
  private share(name: string, text: string): void {
    const data = new systemShare.SharedData({ utd: utd.UniformDataType.PLAIN_TEXT, content: text, title: name });
    new systemShare.ShareController(data).show(this.context(), {
      previewMode: systemShare.SharePreviewMode.DEFAULT, selectionMode: systemShare.SelectionMode.SINGLE
    }).catch((e: Error) => this.failed('没能分享', e));
  }

  private async saveFile(name: string, text: string): Promise<void> {
    try {
      const uris = await new picker.DocumentViewPicker(this.context()).save({ newFileNames: [name] });
      if (uris.length > 0) {
        await saveBytes(uris[0], utf8(text));
        this.toast('已导出');
      }
    } catch (e) {
      this.failed('没能导出', e as Error);
    }
  }

  @Builder
  over(sheet: Sheet) {
    Scroll() {
      Column({ space: 12 }) {
        Text(sheet.title).fontSize(20).fontWeight(FontWeight.Medium).id('scheme-sheet-title')
        if (sheet.typed !== undefined && !sheet.lines) {
          TextInput({ text: this.box, placeholder: sheet.typed }).onChange((v: string) => { this.box = v; }).id('scheme-sheet-name')
        }
        if (sheet.typed !== undefined && sheet.lines) {
          TextArea({ text: this.box, placeholder: sheet.typed })
            .fontSize(14)
            .height(320)
            .onChange((v: string) => { this.box = v; })
            .id('scheme-sheet-text')
        }
        if (this.wrong.length > 0) {
          Text(this.wrong).fontSize(14).fontColor(RED).id('scheme-sheet-wrong')
        }
        if (sheet.map !== undefined) {
          SchemeKeys({ map: sheet.map })
        }
        ForEach(sheet.notes, (n: string) => {
          Text(n).fontSize(14)
        }, (n: string) => n)
        ForEach(sheet.answers, (a: Answer, i: number) => {
          Button(a.text).width('100%').onClick(() => { a.then(); }).id(`scheme-sheet-ok-${i}`)
        }, (a: Answer) => a.text)
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).width('100%').onClick(() => { this.sheet = undefined; }).id('scheme-sheet-no')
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

  build() {
    Column() {
      PageBar({ title: '我的双拼方案', onBack: () => this.onBackPress() })
      Stack({ alignContent: Alignment.BottomEnd }) {
        Scroll() {
          Column({ space: 12 }) {
            if (this.unread.length > 0) {
              Text(this.unread).fontSize(13).fontColor(HINT_TEXT).backgroundColor(HINT_FILL).padding(8).borderRadius(6).id('schemes-unread')
            }
            ForEach(this.shown, (c: Shown) => {
              Column({ space: 8 }) {
                Row({ space: 8 }) {
                  Text(c.row.name).fontSize(17).fontWeight(FontWeight.Medium).layoutWeight(1)
                  if (c.row.inUse) {
                    Text('正在用').fontSize(13).fontColor(BLUE)
                  }
                }
                .width('100%')
                if (c.map !== null) {
                  SchemeKeys({ map: c.map })
                } else {
                  Text('文件读不出，可以删掉后重新导入').fontSize(13).fontColor(RED)
                }
              }
              .padding(12)
              .attributeModifier(CARD)
              .onClick(() => { this.actions(c.row); })
              .id(`scheme-${c.row.stored}`)
            }, (c: Shown) => c.key)
          }
          .padding({ left: 16, right: 16, top: 8, bottom: 96 })
          .width('100%')
        }
        .width('100%')
        .height('100%')
        .align(Alignment.Top)

        if (this.unread.length === 0) {
          Button('＋').fontSize(28).width(56).height(56).margin(24).accessibilityText('添加方案').onClick(() => { this.add(); }).id('schemes-add')
        }
        // one at a time, made anew where another takes its place at once
        ForEach(this.sheet === undefined ? [] : [this.sheet], (sheet: Sheet) => {
          this.over(sheet)
        }, (sheet: Sheet) => `${sheet.title} ${JSON.stringify(sheet.map)}`)
      }
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
