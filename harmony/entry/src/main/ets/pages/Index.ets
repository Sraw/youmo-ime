// The app's home page: whether the keyboard is on and in use, the way to the system's settings, the two packs, a field to
// try it in, and the way to 设置.
import { common } from '@kit.AbilityKit';
import { KeyboardAvoidMode } from '@kit.ArkUI';
import { inputMethod } from '@kit.IMEKit';
import BuildProfile from 'BuildProfile';
import { batteryInfo } from '@kit.BasicServicesKit';
import { fileIo, picker, statfs } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  dataStale, journalNote, PackImport, PackImported, packKind, packReplacing, verifyPacks, voiceDelete, VoiceImport, VoiceImportDone,
  voicePackState, voiceReplacing, voiceSweep
} from 'libyoumo_ohos.so';
import { updated } from '../common/AppVersion';
import { GuideAsk, guideKept, guideOpens, GuideTurn, GUIDE_PAGE, picksNow } from '../common/Guide';
import { imeCurrent, imeReady, pickKeyboard, Ready, turnOnKeyboard } from '../common/ImeReady';
import { dropFieldInfo } from '../common/Journal';
import { askMicrophone, micGranted } from '../common/Microphone';
import { APP_IMPORTS, PackImports, PackRun } from '../common/PackImports';
import { VOICE_IMPORTS, VoiceImports, VoiceRun } from '../common/VoiceImports';
import { settleStopped, SystemThemes, ThemeShelf } from '../common/DrawnTheme';
import { openWeb } from '../common/WebLinks';
import { HOME_PAGE } from '../common/InputMethods';
import { OpenedFiles } from '../common/OpenedFiles';
import { lookForPack, PACK_NAME, PACK_PAGES, PackFound, packLine } from '../common/Packs';
import { keepLayoutGestures } from '../common/LayoutGestures';
import { pinyinLayout } from '../common/GuideLayout';
import { INTRO_SEEN, NO_SHARED_DATA, SettingsStore, ThemeChoice, Writer } from '../common/Settings';
import { Restores } from '../common/Restores';
import { SystemPacks } from '../common/SystemPacks';
import { SearchAim } from '../common/SearchAim';
import { BLUE, CARD, Chevron, GREY, HINT_FILL, HINT_TEXT, INSETS, MAX_WIDTH, OK, PAGE, RED, TEXT } from '../common/Look';

// the 123 share every release's packs are put in (the app is offline: the browser downloads them)
// the system's 设置 app on its 输入法 page (seen on emulators only); a uri it does not know opens an empty page and no
// error, so what is told holds for either
// the picker opens here: the browser puts the packs it downloads in Download
const DOWNLOADS = 'file://docs/storage/Users/currentUser/Download';


class LibraryRun implements PackRun {
  private readonly made: PackImport = new PackImport();

  run(fd: number, dir: string, free: number, own: number): Promise<PackImported> {
    return this.made.run(fd, dir, free, own);
  }

  progress(): number {
    return this.made.progress();
  }

  cancel(): void {
    this.made.cancel();
  }
}

class VoiceLibraryRun implements VoiceRun {
  private readonly made: VoiceImport = new VoiceImport();

  run(fd: number, offset: number, length: number, root: string, free: number): Promise<VoiceImportDone> {
    return this.made.run(fd, offset, length, root, free);
  }

  progress(): number {
    return this.made.progress();
  }

  cancel(): void {
    this.made.cancel();
  }
}

@Entry
@ComponentV2
struct Index {
  @Local told: string = '';
  @Local imports: PackImports = APP_IMPORTS;
  @Local state: string = '';
  // an imported file is there, of use or not
  @Local there: boolean = false;
  // the version of the app's own pack, 0 for none that works (a debug build's), less before the first look
  @Local own: number = -1;
  @Local shared: boolean = true;
  @Local voices: VoiceImports = VOICE_IMPORTS;
  @Local voiceLine: string = '';
  // a voice pack is there, of use or not
  @Local voiceThere: boolean = false;
  @Local voiceReady: boolean = false;
  @Local micAllowed: boolean = true;
  @Local ready: Ready = Ready.UNKNOWN;
  // the one in use, also in BASIC, where it does not start
  @Local current: boolean = false;
  // the text pack is there and the keyboard can type with it
  @Local packOk: boolean = false;
  // the words and models this build brought are over half a year old
  @Local stale: boolean = false;
  private store: SettingsStore | undefined = undefined;
  private finding: boolean = false;
  // what is there of an earlier version was looked at
  private looked: boolean = false;
  // a page opened from here is on its way, this one still the top: no guide over it
  private leaving: boolean = false;
  private verifying: boolean = false;
  // asked while it ran: the second of two packs picked may have come in behind it
  private verifyAgain: boolean = false;
  // the system's picker and the keyboard's own switch change the input method without the page being shown again
  private readonly imeChanged = (): void => {
    this.lookReady();
  };
  private readonly scroller: Scroller = new Scroller();
  private aim: SearchAim | undefined = undefined;
  // when the search last sent here: the page's params stay as they were
  private aimedAt: number = 0;

  aboutToAppear(): void {
    try {
      inputMethod.getSetting().on('imeChange', this.imeChanged);
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'ime change: %{public}s', (e as Error).message);
    }
    this.store = SettingsStore.of(this.context(), Writer.APP);
    this.findData();
    // of a restore the last process did not see through: 备份与恢复 may not be opened for long
    Restores.started.then(() => {
      const left = Restores.tooMany();
      if (left.length > 0) {
        this.getUIContext().showAlertDialog({ title: '上次恢复的备份', message: left, confirm: { value: '确定', action: () => {} } });
      }
    });
    OpenedFiles.home = () => {
      this.openedPack();
    };
  }

  private lookAge(): void {
    try {
      this.stale = dataStale(BuildProfile.WORDS_RELEASES.split(', '), BuildProfile.COMMIT_TIME, Date.now());
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'data: %{public}s', (e as Error).message);
    }
  }

  private findData(): void {
    const store = this.store;
    if (store === undefined || this.finding) {
      return;
    }
    this.finding = true;
    store.migrate().catch((e: Error) => hilog.warn(0x5970, 'youmo', 'data: %{public}s', e.message))
      .finally(() => {
        this.finding = false;
        this.look();
        if (store.dataReady) {
          this.looked = true;
          // a new install is told by nothing written yet: before anything is
          this.lookReady().finally(() => {
            keepLayoutGestures(store);
            this.sweepVoice();
            dropFieldInfo(store);
            this.themeCrashed(store);
            this.verify();
          });
        }
      });
  }

  onPageHide(): void {
    this.aim?.stop();
    this.getUIContext().setKeyboardAvoidMode(KeyboardAvoidMode.OFFSET);
  }

  aboutToDisappear(): void {
    try {
      inputMethod.getSetting().off('imeChange', this.imeChanged);
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'ime change: %{public}s', (e as Error).message);
    }
  }

  onPageShow(): void {
    this.leaving = false;
    // shrunk over the keyboard, not pushed up: pushed, the title went under the status bar
    this.getUIContext().setKeyboardAvoidMode(KeyboardAvoidMode.RESIZE);
    this.look();
    this.lookReady();
    this.lookAge();
    this.verify();
    const ask = SearchAim.asked(this.getUIContext());
    if (ask !== undefined && ask.asked !== this.aimedAt) {
      this.aimedAt = ask.asked;
      this.aim = new SearchAim(this.getUIContext(), this.getUniqueId(), this.scroller, false);
      this.aim.point(ask.aim);
    }
    // denied as the app started, there again since
    if (this.store?.dataReady === false) {
      this.findData();
    }
  }

  // asked anew at each showing: the user comes back from the system's settings or its picker
  private lookReady(): Promise<void> {
    const own = this.context().abilityInfo.bundleName;
    this.current = imeCurrent(own);
    return imeReady(own).then((ready: Ready) => {
      this.ready = ready;
      this.lead();
    });
  }

  // the guide or an intro, once an opening; not over another page opened meanwhile
  private lead(): void {
    const store = this.store;
    const router = this.getUIContext().getRouter();
    if (store === undefined || !store.dataReady || !this.looked || !GuideTurn.due || this.leaving ||
      router.getState().path + router.getState().name !== HOME_PAGE) {
      return;
    }
    // this page brought up over the guide by the keyboard: that one waits under it
    if (router.getStateByUrl(GUIDE_PAGE).length > 0) {
      return;
    }
    const s = store.read();
    // not judged by settings that did not read
    if (!s.appOk || !s.imeOk) {
      return;
    }
    const by = GuideTurn.take();
    const enabled = this.ready === Ready.ON || this.ready === Ready.CURRENT;
    if (s.introSeen === undefined) {
      hilog.info(0x5970, 'youmo', 'guide: judged, written %{public}s, by the keyboard %{public}s, keyboard on %{public}s, updated %{public}s',
        `${s.written}`, `${s.imeWritten}`, `${enabled}`, `${updated()}`);
    }
    const puts = (all: [string, string | boolean][]): void => all.forEach((p: [string, string | boolean]) => {
      store.put(p[0], p[1]).catch((e: Error) => hilog.warn(0x5970, 'youmo', 'guide: %{public}s', e.message));
    });
    const kept = guideKept(s, enabled, updated(), this.there, puts);
    const shows = guideOpens(kept, picksNow(s), enabled, this.current, GuideTurn.skipped, by, () => pinyinLayout(store, s));
    hilog.info(0x5970, 'youmo', 'guide: %{public}s, by %{public}s', shows.kind, by);
    if (shows.kind === 'none') {
      if (shows.seen !== undefined && shows.seen !== null) {
        puts([[INTRO_SEEN, shows.seen]]);
      }
      return;
    }
    const ask: GuideAsk = { shows: shows, enabled: enabled };
    router.pushUrl({ url: GUIDE_PAGE, params: ask }).catch((e: Error) => hilog.error(0x5970, 'youmo', 'guide: %{public}s', e.message));
  }

  private openSettings(): void {
    this.leaving = true;
    this.getUIContext().getRouter().pushUrl({ url: 'pages/Settings' }).catch((e: Error) => {
      this.leaving = false;
      hilog.error(0x5970, 'youmo', 'settings: %{public}s', e.message);
    });
  }

  @Monitor('imports.packs')
  packsChanged(): void {
    this.look();
  }

  @Monitor('voices.packs')
  voicesChanged(): void {
    this.lookVoice();
  }

  private voiceRoot(): string | undefined {
    const store = this.store;
    return store !== undefined && store.dataReady && store.shared ? store.dataFiles.path('.') : undefined;
  }

  // the generations an import replaced, at the app's start: a keyboard that read one let go of it at its next field
  private sweepVoice(): void {
    const root = this.voiceRoot();
    if (root === undefined || this.voices.running) {
      return;
    }
    try {
      voiceSweep(root);
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'voice sweep: %{public}s', (e as Error).message);
    }
  }

  private lookVoice(): void {
    this.micAllowed = micGranted();
    const root = this.voiceRoot();
    if (root === undefined) {
      this.voiceThere = false;
      this.voiceReady = false;
      this.voiceLine = this.store?.dataReady === true ? '读不到和键盘共用的数据目录，导入不了语音包' : '语音包现在读不了';
      return;
    }
    try {
      const s = voicePackState(root);
      this.voiceLine = s.line;
      this.voiceThere = s.state !== 'missing';
      this.voiceReady = s.state === 'ready';
    } catch (e) {
      // not read: no button may act on what was there before
      this.voiceThere = false;
      this.voiceReady = false;
      this.voiceLine = `语音包现在读不了：${(e as Error).message}`;
    }
  }

  // the packs read through where due, as Android's PackStore: a copy the storage changed says so before it types nonsense
  private verify(): void {
    const root = this.voiceRoot();
    if (root === undefined) {
      return;
    }
    if (this.verifying) {
      this.verifyAgain = true;
      return;
    }
    this.verifying = true;
    const charge = batteryInfo.chargingStatus;
    verifyPacks(root, charge === batteryInfo.BatteryChargeState.ENABLE || charge === batteryInfo.BatteryChargeState.FULL)
      .then((damaged: boolean) => {
        if (damaged) {
          journalNote('a pack is damaged', '');
          this.look();
        }
      })
      .catch((e: Error) => hilog.warn(0x5970, 'youmo', 'verify: %{public}s', e.message))
      .finally(() => {
        this.verifying = false;
        if (this.verifyAgain) {
          this.verifyAgain = false;
          this.verify();
        }
      });
  }

  private confirmed(title: string, message: string, yes: string, no: string = '取消'): Promise<boolean> {
    return new Promise<boolean>((done: (yes: boolean) => void) => {
      this.getUIContext().showAlertDialog({
        title: title,
        message: message,
        autoCancel: false,
        primaryButton: { value: no, action: () => done(false) },
        secondaryButton: { value: yes, action: () => done(true) },
        cancel: () => done(false)
      });
    });
  }

  // one or both packs picked at once, each to where its manifest says; one that is neither is refused at [asked]'s row
  private async pickPacks(asked: string): Promise<void> {
    const said = asked === 'voice' ? this.voices : this.imports;
    // the keyboard up on a field here would keep its gate until another field
    this.getUIContext().getFocusController().clearFocus();
    try {
      const uris = await new picker.DocumentViewPicker(this.context()).select({ maxSelectNumber: 2, defaultFilePathUri: DOWNLOADS });
      for (const uri of uris) {
        await this.importOne(uri, asked);
      }
    } catch (e) {
      said.said = `导入失败：${(e as Error).message}`;
    }
  }

  private async importOne(uri: string, asked: string): Promise<void> {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    let kind = '';
    try {
      if (!store.dataReady) {
        await store.migrate();
        this.look();
      }
      const root = this.voiceRoot();
      const file = fileIo.openSync(uri, fileIo.OpenMode.READ_ONLY);
      try {
        kind = root !== undefined ? packKind(file.fd, root) : '';
      } finally {
        fileIo.closeSync(file);
      }
    } catch (e) {
      // the import below says why
      hilog.warn(0x5970, 'youmo', 'pack: %{public}s', (e as Error).message);
    }
    const voice = (kind.length > 0 ? kind : asked) === 'voice';
    if (voice ? this.voices.running : this.imports.running) {
      this.getUIContext().getPromptAction().showToast({ message: '正在导入，请稍候' });
    } else if (voice) {
      await this.importVoice(uri);
    } else {
      await this.importPack(uri);
    }
    this.verify();
  }

  private async importVoice(uri: string): Promise<void> {
    if (this.voices.running) {
      return;
    }
    try {
      const root = this.voiceRoot();
      if (root === undefined) {
        return;
      }
      // read before the file is open: a throw past the confirmation would leave it open
      const free = statfs.getFreeSizeSync(root);
      const file = fileIo.openSync(uri, fileIo.OpenMode.READ_ONLY);
      let go = false;
      try {
        const asked = voiceReplacing(file.fd, 0, root);
        go = asked.length === 0 || await this.confirmed('替换语音包？', asked, '替换');
      } finally {
        if (!go) {
          fileIo.closeSync(file);
        }
      }
      if (!go) {
        return;
      }
      await this.voices.start(new VoiceLibraryRun(), file.fd, () => fileIo.closeSync(file), root, free);
    } catch (e) {
      this.voices.said = `导入失败：${(e as Error).message}`;
    }
  }

  // a pack opened from another app: which of the two it is, its manifest says
  private async openedPack(): Promise<void> {
    const opened = OpenedFiles.take(HOME_PAGE);
    const store = this.store;
    if (opened === undefined || store === undefined || !await this.confirmed('资源包', '您想导入这个资源包吗？', '确定')) {
      return;
    }
    await this.importOne(opened, 'text');
  }

  private deleteVoice(): void {
    this.getUIContext().showAlertDialog({
      title: '删除语音包？',
      message: '删除后语音输入用不了，要用时再导入。语音写法和语音设置都留着。',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: {
        value: '删除', fontColor: RED, action: () => {
          const root = this.voiceRoot();
          try {
            if (root !== undefined) {
              this.voices.delete(() => voiceDelete(root));
            }
          } catch (e) {
            this.voices.said = `没能删除：${(e as Error).message}`;
          }
        }
      }
    });
  }

  private allowMicrophone(): void {
    askMicrophone(this.context()).then(() => this.lookVoice());
  }

  private context(): common.UIAbilityContext {
    return this.getUIContext().getHostContext() as common.UIAbilityContext;
  }

  // ThemeManager.packCrashed: the settings on a theme the keyboard died drawing go back to the default
  private themeCrashed(store: SettingsStore): void {
    const disk = new SystemThemes(() => store);
    const said = settleStopped(disk, store.read(), (c: ThemeChoice) => new ThemeShelf(disk, false).label(c),
      (puts: [string, string | boolean][]) => store.change(puts, []));
    if (said.length > 0) {
      this.getUIContext().showAlertDialog({ message: said, confirm: { value: '确定', action: () => {} } });
    }
  }

  private look(): void {
    this.lookVoice();
    if (this.store === undefined) {
      return;
    }
    const packs = new SystemPacks(this.store, this.context());
    this.shared = packs.shared();
    if (!this.store.dataReady) {
      this.packOk = false;
      this.own = lookForPack(packs).own;
      this.state = this.shared ? '文字包现在读不了' : NO_SHARED_DATA;
      return;
    }
    const files = this.store.dataFiles;
    this.packOk = false;
    try {
      this.imports.dropPartial((name: string) => files.remove(name));
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'import: %{public}s', (e as Error).message);
    }
    const look = lookForPack(packs, packs.noted());
    look.pack?.close();
    this.there = look.imported() || look.beside !== undefined;
    this.own = look.own;
    if (!this.shared) {
      this.state = NO_SHARED_DATA;
    } else if (look.pack === undefined) {
      this.state = look.found === PackFound.NONE ? '还没有文字包，导入后才能打字' : '文字包现在读不了';
    } else {
      this.packOk = look.state?.gate.length === 0;
      this.state = packLine(look);
    }
  }

  private async importPack(uri: string): Promise<void> {
    const store = this.store;
    if (store === undefined || this.imports.running) {
      return;
    }
    try {
      const dir = store.dataFiles.path('.');
      const free = statfs.getFreeSizeSync(dir);
      const own = Math.max(this.own, 0);
      const file = fileIo.openSync(uri, fileIo.OpenMode.READ_ONLY);
      let go = false;
      try {
        const older = packReplacing(file.fd, dir, own);
        go = older.length === 0 ||
          await this.confirmed('替换文字包？', `手机上是更新的 v${older[0]}，要换成 v${older[1]} 吗？`, '替换', '保留');
        if (!go) {
          this.imports.kept(older[0], older[1]);
        }
      } finally {
        if (!go) {
          fileIo.closeSync(file);
        }
      }
      if (go) {
        await this.imports.start(new LibraryRun(), file.fd, () => fileIo.closeSync(file), dir, free, own);
      }
    } catch (e) {
      this.imports.said = `导入失败：${(e as Error).message}`;
    }
  }

  private deletePack(): void {
    this.getUIContext().showAlertDialog({
      title: this.own > 0 ? '删除导入的文字包？' : '删除文字包？',
      message: this.own > 0 ? `删除后用应用自带的 v${this.own}。学到的词和设置都留着。` :
        '删除后要重新导入才能打字。学到的词和设置都留着。',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: {
        value: '删除', fontColor: RED, action: () => {
          try {
            this.imports.delete(() => this.store?.dataFiles.remove(PACK_NAME), this.own);
          } catch (e) {
            this.imports.said = `没能删除：${(e as Error).message}`;
          }
        }
      }
    });
  }

  @Builder
  pack() {
    Row() {
      Column({ space: 2 }) {
        Text('文字包').fontSize(16).fontColor(TEXT)
        Text(this.state).fontSize(13).fontColor(this.packOk || this.imports.running ? GREY : RED).id('pack-state')
      }
      .alignItems(HorizontalAlign.Start)
      .layoutWeight(1)
      if (!this.imports.running && this.shared && this.there) {
        Button('删除', { buttonStyle: ButtonStyleMode.TEXTUAL, role: ButtonRole.ERROR, controlSize: ControlSize.SMALL })
          .onClick(() => this.deletePack())
          .id('pack-delete')
      }
    }
    .width('100%')
    if (this.imports.running) {
      Row({ space: 12 }) {
        Progress({ value: this.imports.progress * 100, total: 100, type: ProgressType.Linear })
          .layoutWeight(1)
          .id('pack-progress')
        Text(`${Math.floor(this.imports.progress * 100)}%`).fontSize(13).fontColor(GREY)
        Button('取消', { buttonStyle: ButtonStyleMode.NORMAL, controlSize: ControlSize.SMALL })
          .onClick(() => this.imports.cancel())
          .id('pack-cancel')
      }
      .width('100%')
    } else if (this.shared) {
      Button(this.own > 0 ? '导入更新的文字包' : this.there ? '换一个文字包' : '导入文字包', {
        buttonStyle: this.packOk ? ButtonStyleMode.NORMAL : ButtonStyleMode.EMPHASIZED, controlSize: ControlSize.SMALL
      })
        .onClick(() => {
          this.pickPacks('text');
        })
        .id('pack-import')
    }
    if (this.imports.said.length > 0) {
      Text(this.imports.said).fontSize(13).fontColor(GREY).id('pack-said')
    }
    Text(`${this.own > 0 ? '语音包' : '文字包和语音包'}用浏览器下载（应用不联网）：`).fontSize(13).fontColor(GREY).id('pack-download')
    Row({ space: 12 }) {
      ForEach(Array.from(PACK_PAGES.keys()), (from: string) => {
        Button(from, { buttonStyle: ButtonStyleMode.NORMAL, controlSize: ControlSize.SMALL })
          .onClick(() => openWeb(this.getUIContext(), PACK_PAGES.get(from) as string))
          .id(`pack-download-${from}`)
      }, (from: string) => from)
    }
  }

  @Builder
  voice() {
    Row() {
      Column({ space: 2 }) {
        Text('语音包（可选）').fontSize(16).fontColor(TEXT)
        Text(this.voices.running ? '正在导入…' : this.voiceLine).fontSize(13).fontColor(GREY).id('voice-pack-state')
      }
      .alignItems(HorizontalAlign.Start)
      .layoutWeight(1)
      if (!this.voices.running && this.shared && this.voiceThere) {
        Button('删除', { buttonStyle: ButtonStyleMode.TEXTUAL, role: ButtonRole.ERROR, controlSize: ControlSize.SMALL })
          .onClick(() => this.deleteVoice())
          .id('voice-pack-delete')
      }
    }
    .width('100%')
    if (this.voices.running) {
      Row({ space: 12 }) {
        Progress({ value: this.voices.progress * 100, total: 100, type: ProgressType.Linear })
          .layoutWeight(1)
          .id('voice-pack-progress')
        Text(`${Math.floor(this.voices.progress * 100)}%`).fontSize(13).fontColor(GREY)
        Button('取消', { buttonStyle: ButtonStyleMode.NORMAL, controlSize: ControlSize.SMALL })
          .onClick(() => this.voices.cancel())
          .id('voice-pack-cancel')
      }
      .width('100%')
    } else if (this.shared) {
      Row({ space: 12 }) {
        Button(this.voiceThere ? '换一个语音包' : '导入语音包', { buttonStyle: ButtonStyleMode.NORMAL, controlSize: ControlSize.SMALL })
          .onClick(() => {
            this.pickPacks('voice');
          })
          .id('voice-pack-import')
        // asked for here, once there is a pack to talk with: the keyboard cannot ask
        if (this.voiceReady && !this.micAllowed) {
          Button('允许使用麦克风', { controlSize: ControlSize.SMALL }).onClick(() => this.allowMicrophone()).id('voice-microphone')
        }
      }
    }
    if (this.voices.said.length > 0) {
      Text(this.voices.said).fontSize(13).fontColor(GREY).id('voice-pack-said')
    }
  }

  private stepDone(n: number): boolean {
    return n === 1 ? this.packOk : n === 2 ? this.ready === Ready.ON || this.ready === Ready.CURRENT : this.current;
  }

  // the pack's step is a build's without its own
  private stepNumber(n: number): number {
    return this.own === 0 ? n : n - 1;
  }

  private stepTitle(n: number): string {
    return n === 1 ? '导入文字包' : n === 2 ? '在系统设置里打开幽默输入法' : '选作当前输入法';
  }

  private stepDetail(n: number): string {
    if (n === 1) {
      return '在下面「资源包」里导入：没有它键盘打不了字';
    }
    if (n === 2) {
      return this.ready === Ready.BASIC ? '现在是「基础模式」：在「设置 → 系统 → 输入法」里点幽默输入法，选「完整体验模式」' :
        '到「设置 → 系统 → 输入法」里打开幽默输入法，选「完整体验模式」';
    }
    return '在下面的框里点一下调出键盘，再点键盘下方右边的键盘图标，选幽默输入法';
  }

  // reads the page's state itself: a builder's plain arguments are copied once and would not follow it
  @Builder
  step(n: number) {
    Row({ space: 12 }) {
      Stack() {
        if (this.stepDone(n)) {
          SymbolGlyph($r('sys.symbol.checkmark')).fontSize(14).fontColor([Color.White])
        } else {
          Text(`${this.stepNumber(n)}`).fontSize(13).fontColor(BLUE).fontWeight(FontWeight.Medium)
        }
      }
      .width(24)
      .height(24)
      .borderRadius(12)
      .backgroundColor(this.stepDone(n) ? OK : Color.Transparent)
      .border(this.stepDone(n) ? { width: 0 } : { width: 1.5, color: BLUE })
      .accessibilityText(this.stepDone(n) ? `第 ${this.stepNumber(n)} 步，已完成` : `第 ${this.stepNumber(n)} 步`)
      Column({ space: 2 }) {
        Text(this.stepTitle(n)).fontSize(15).fontColor(this.stepDone(n) ? GREY : TEXT)
        if (!this.stepDone(n)) {
          Text(this.stepDetail(n)).fontSize(13).fontColor(GREY)
        }
      }
      .alignItems(HorizontalAlign.Start)
      .layoutWeight(1)
    }
    .alignItems(VerticalAlign.Top)
    .width('100%')
    .padding({ top: 10, bottom: 10 })
    .id(n === 1 ? 'home-step-pack' : n === 2 ? 'home-step-on' : 'home-step-current')
  }

  @Builder
  steps() {
    Column() {
      if (this.own === 0) {
        this.step(1)
      }
      this.step(2)
      if (this.ready !== Ready.ON && this.ready !== Ready.CURRENT) {
        Button('去系统设置', { controlSize: ControlSize.SMALL })
          .margin({ left: 36, bottom: 8 })
          .onClick(() => turnOnKeyboard(this.getUIContext()))
          .id('home-system-settings')
      }
      this.step(3)
      if (this.ready === Ready.ON) {
        Button('换输入法', { buttonStyle: ButtonStyleMode.NORMAL, controlSize: ControlSize.SMALL })
          .margin({ left: 36, bottom: 8 })
          .onClick(() => pickKeyboard())
          .id('home-pick-keyboard')
      }
    }
    .attributeModifier(CARD)
  }

  @Builder
  section(title: string) {
    Text(title).fontSize(14).fontColor(GREY).fontWeight(FontWeight.Medium).margin({ left: 16, top: 20, bottom: 8 })
  }

  build() {
    Column() {
      Scroll(this.scroller) {
        Column() {
          Row({ space: 14 }) {
            Image($r('app.media.app_icon')).width(52).height(52).borderRadius(14).accessibilityLevel('no')
            Column({ space: 2 }) {
              Text('幽默输入法').fontSize(24).fontWeight(FontWeight.Bold).fontColor(TEXT)
              Text('拼音、双拼、五笔等码表、笔画、英文和语音输入').fontSize(13).fontColor(GREY)
            }
            .alignItems(HorizontalAlign.Start)
            .layoutWeight(1)
            Button({ type: ButtonType.Circle }) {
              SymbolGlyph($r('sys.symbol.gearshape')).fontSize(22).fontColor([TEXT])
            }
            .width(44)
            .height(44)
            .backgroundColor($r('sys.color.comp_background_tertiary'))
            .accessibilityText('设置')
            .onClick(() => this.openSettings())
            .id('open-settings')
          }
          .width('100%')
          .padding({ left: 4, top: 16, bottom: 4 })

          if (this.stale) {
            Column({ space: 2 }) {
              Text('这一版已超过半年').fontSize(15).fontColor(HINT_TEXT)
              Text('新词随新版本发布，到应用市场看看有没有更新').fontSize(13).fontColor(HINT_TEXT)
            }
            .alignItems(HorizontalAlign.Start)
            .width('100%')
            .padding(12)
            .margin({ top: 12 })
            .borderRadius(12)
            .backgroundColor(HINT_FILL)
            .accessibilityGroup(true)
            .id('home-stale')
          }
          Text(this.ready === Ready.CURRENT && this.packOk ? '已经可以用了' : '开始使用')
            .fontSize(14).fontColor(GREY).fontWeight(FontWeight.Medium).margin({ left: 16, top: 20, bottom: 8 })
          this.steps()

          this.section('试一试')
          Column({ space: 8 }) {
            if (BuildProfile.UAT) {
              // what an app is told the field holds: not a word that is only its preview text. Above the
              // field: below it the keyboard covers it
              Row() {
                Text('App 收到：').fontSize(14).fontColor(GREY)
                // the rest of the card's width and one line: a long text would run out of the card and push the field down
                Text(this.told).fontSize(14).fontColor(GREY).layoutWeight(1).maxLines(1)
                  .textOverflow({ overflow: TextOverflow.Ellipsis }).id('try-told')
              }
            }
            TextArea({ placeholder: '在这里打几个字试试' })
              .height(88)
              .backgroundColor($r('sys.color.comp_background_tertiary'))
              .id('try-lines')
              .onChange((value: string) => {
                this.told = value;
              })
            if (BuildProfile.UAT) {
              // an email's, an address's and a number's field, for uat.py
              TextInput({ placeholder: '邮箱：字母和 . 原样' }).type(InputType.Email).id('try-email')
              TextInput({ placeholder: '网址' }).type(InputType.URL).id('try-url')
              TextInput({ placeholder: '数字' }).type(InputType.Number).id('try-number')
            }
          }
          .attributeModifier(CARD)
          .padding(12)

          this.section('资源包')
          Column({ space: 10 }) {
            this.pack()
            Divider().color($r('sys.color.comp_divider')).margin({ top: 4, bottom: 4 })
            this.voice()
          }
          .attributeModifier(CARD)
          .padding(16)

          Column() {
            Row({ space: 14 }) {
              Stack() {
                SymbolGlyph($r('sys.symbol.gearshape')).fontSize(18).fontColor([Color.White])
              }
              .width(32)
              .height(32)
              .borderRadius(9)
              .backgroundColor('#0A59F7')
              .accessibilityLevel('no')
              Column({ space: 2 }) {
                Text('设置').fontSize(16).fontColor(TEXT)
                Text('输入法、词库、外观、按键、语音、备份……').fontSize(13).fontColor(GREY)
              }
              .alignItems(HorizontalAlign.Start)
              .layoutWeight(1)
              Chevron()
            }
            .width('100%')
            .constraintSize({ minHeight: 64 })
            .onClick(() => this.openSettings())
            .id('home-settings')
          }
          .attributeModifier(CARD)
          .margin({ top: 20 })
        }
        .padding({ left: 16, right: 16, bottom: 24 + INSETS.bottom })
        .width('100%')
        .constraintSize({ maxWidth: MAX_WIDTH })
        .alignItems(HorizontalAlign.Start)
      }
      .width('100%')
      .layoutWeight(1)
      .align(Alignment.Top)
      .edgeEffect(EdgeEffect.Spring)
    }
    .width('100%')
    .height('100%')
    // the scroll ends under the status bar, not behind it; clear of a cutout turned to a side
    .padding({ top: INSETS.top, left: INSETS.left, right: INSETS.right })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor(PAGE)
  }
}
