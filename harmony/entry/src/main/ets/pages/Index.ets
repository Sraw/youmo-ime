// The app's home page: the text pack, the voice pack, how to turn the input method on, and fields to try it in.
import { common } from '@kit.AbilityKit';
import BuildProfile from 'BuildProfile';
import { fileIo, picker, statfs } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  PackImport, PackImported, packState, voiceDelete, VoiceImport, VoiceImportDone, voicePackState, voiceReplacing, voiceSweep
} from 'libyoumo_ohos.so';
import { askMicrophone, micGranted } from '../common/Microphone';
import { APP_IMPORTS, PackImports, PackRun } from '../common/PackImports';
import { VOICE_IMPORTS, VoiceImports, VoiceRun } from '../common/VoiceImports';
import { settleStopped, SystemThemes, ThemeShelf } from '../common/DrawnTheme';
import { lookForPack, PACK_NAME, PackFound, PackGate, SystemPacks } from '../common/Packs';
import { SettingsStore, ThemeChoice, Writer } from '../common/Settings';

const GREY = '#57606A';
const RED = '#CF222E';

class LibraryRun implements PackRun {
  private readonly made: PackImport = new PackImport();

  run(fd: number, dir: string, free: number): Promise<PackImported> {
    return this.made.run(fd, dir, free);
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
  // a file is there, of use or not
  @Local there: boolean = false;
  @Local shared: boolean = true;
  @Local voices: VoiceImports = VOICE_IMPORTS;
  @Local voiceLine: string = '';
  // a voice pack is there, of use or not
  @Local voiceThere: boolean = false;
  @Local voiceReady: boolean = false;
  @Local micAllowed: boolean = true;
  private store: SettingsStore | undefined = undefined;

  aboutToAppear(): void {
    const store = SettingsStore.of(this.context(), Writer.APP);
    this.store = store;
    store.migrate().catch((e: Error) => hilog.warn(0x5970, 'youmo', 'data: %{public}s', e.message))
      .finally(() => {
        this.look();
        this.sweepVoice();
        this.themeCrashed(store);
      });
  }

  onPageShow(): void {
    this.look();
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
      this.voiceLine = this.store?.dataReady === true ? '这个安装包没有应用数据组，导入不了语音包' : '语音包现在读不了';
      return;
    }
    try {
      const s = voicePackState(root);
      this.voiceLine = s.line;
      this.voiceThere = s.state !== 'missing';
      this.voiceReady = s.state === 'ready';
    } catch (e) {
      this.voiceLine = `语音包现在读不了：${(e as Error).message}`;
    }
  }

  private confirmed(message: string): Promise<boolean> {
    return new Promise<boolean>((done: (yes: boolean) => void) => {
      this.getUIContext().showAlertDialog({
        title: '替换语音包？',
        message: message,
        autoCancel: false,
        primaryButton: { value: '取消', action: () => done(false) },
        secondaryButton: { value: '替换', action: () => done(true) }
      });
    });
  }

  private async importVoice(): Promise<void> {
    const store = this.store;
    if (store === undefined || this.voices.running) {
      return;
    }
    try {
      const uris = await new picker.DocumentViewPicker(this.context()).select({ maxSelectNumber: 1 });
      if (uris.length === 0) {
        return;
      }
      if (!store.dataReady) {
        await store.migrate();
      }
      const root = this.voiceRoot();
      if (root === undefined) {
        return;
      }
      const file = fileIo.openSync(uris[0], fileIo.OpenMode.READ_ONLY);
      let go = false;
      try {
        const asked = voiceReplacing(file.fd, 0, root);
        go = asked.length === 0 || await this.confirmed(asked);
      } finally {
        if (!go) {
          fileIo.closeSync(file);
        }
      }
      if (!go) {
        return;
      }
      await this.voices.start(new VoiceLibraryRun(), file.fd, () => fileIo.closeSync(file), root, statfs.getFreeSizeSync(root));
    } catch (e) {
      this.voices.said = `导入失败：${(e as Error).message}`;
    }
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
      (key: string, value: string) => store.put(key, value));
    if (said.length > 0) {
      this.getUIContext().showAlertDialog({ message: said, confirm: { value: '确定', action: () => {} } });
    }
  }

  private look(): void {
    this.lookVoice();
    if (this.store === undefined || !this.store.dataReady) {
      this.state = '文字包现在读不了';
      return;
    }
    const files = this.store.dataFiles;
    try {
      this.imports.dropPartial((name: string) => files.remove(name));
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'import: %{public}s', (e as Error).message);
    }
    const packs = new SystemPacks(this.store, this.context().resourceManager);
    this.shared = packs.shared();
    const look = lookForPack(packs);
    look.pack?.close();
    this.there = look.found === PackFound.THERE;
    if (!this.shared) {
      this.state = this.there ? '文字包在安装包里（这个安装包没有应用数据组，不能导入）' : '这个安装包里没有文字包，也没有应用数据组，导入不了：请换一个安装包';
    } else if (look.pack === undefined) {
      this.state = look.found === PackFound.NONE ? '还没有文字包，导入后才能打字' : '文字包现在读不了';
    } else {
      const s = packState(look.pack.path);
      this.state = s.gate.length === 0 ? `文字包 v${s.version}（${Math.round(s.size / 1e6)} MB）` :
        PackGate.refused(s.gate, s.version)?.title ?? '文字包现在读不了';
    }
  }

  private async importPack(): Promise<void> {
    const store = this.store;
    if (store === undefined || this.imports.running) {
      return;
    }
    // the keyboard up on a field here would keep its gate until another field
    this.getUIContext().getFocusController().clearFocus();
    try {
      const uris = await new picker.DocumentViewPicker(this.context()).select({ maxSelectNumber: 1 });
      if (uris.length === 0) {
        return;
      }
      if (!store.dataReady) {
        await store.migrate();
      }
      const dir = store.dataFiles.path('.');
      const free = statfs.getFreeSizeSync(dir);
      const file = fileIo.openSync(uris[0], fileIo.OpenMode.READ_ONLY);
      await this.imports.start(new LibraryRun(), file.fd, () => fileIo.closeSync(file), dir, free);
    } catch (e) {
      this.imports.said = `导入失败：${(e as Error).message}`;
    }
  }

  private deletePack(): void {
    this.getUIContext().showAlertDialog({
      title: '删除文字包？',
      message: '删除后要重新导入才能打字。学到的词和设置都留着。',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: {
        value: '删除', fontColor: RED, action: () => {
          try {
            this.imports.delete(() => this.store?.dataFiles.remove(PACK_NAME));
          } catch (e) {
            this.imports.said = `没能删除：${(e as Error).message}`;
          }
        }
      }
    });
  }

  @Builder
  pack() {
    Text(this.state).fontSize(16).id('pack-state')
    if (this.imports.running) {
      Progress({ value: this.imports.progress * 100, total: 100, type: ProgressType.Linear }).width('100%').id('pack-progress')
      Button('取消导入').onClick(() => this.imports.cancel()).id('pack-cancel')
    } else if (this.shared) {
      Row({ space: 12 }) {
        Button('导入文字包').onClick(() => {
          this.importPack();
        }).id('pack-import')
        if (this.there) {
          Button('删除').backgroundColor(GREY).onClick(() => this.deletePack()).id('pack-delete')
        }
      }
    }
    if (this.imports.said.length > 0) {
      Text(this.imports.said).fontSize(14).fontColor(GREY).id('pack-said')
    }
  }

  @Builder
  voice() {
    Text(this.voiceLine).fontSize(16).id('voice-pack-state')
    if (this.voices.running) {
      Progress({ value: this.voices.progress * 100, total: 100, type: ProgressType.Linear }).width('100%').id('voice-pack-progress')
      Button('取消导入').onClick(() => this.voices.cancel()).id('voice-pack-cancel')
    } else if (this.shared) {
      Row({ space: 12 }) {
        Button(this.voiceThere ? '替换语音包' : '导入语音包').onClick(() => {
          this.importVoice();
        }).id('voice-pack-import')
        if (this.voiceThere) {
          Button('删除').backgroundColor(GREY).onClick(() => this.deleteVoice()).id('voice-pack-delete')
        }
      }
    }
    // asked for here, once there is a pack to talk with: the keyboard cannot ask
    if (this.voiceReady && !this.micAllowed) {
      Button('允许使用麦克风').onClick(() => this.allowMicrophone()).id('voice-microphone')
    }
    if (this.voices.said.length > 0) {
      Text(this.voices.said).fontSize(14).fontColor(GREY).id('voice-pack-said')
    }
  }

  build() {
    Scroll() {
      Column({ space: 16 }) {
        Text('幽默输入法').fontSize(28).fontWeight(FontWeight.Bold)
        Text('鸿蒙测试版：拼音、双拼、五笔等码表、笔画、英文和语音输入。').fontSize(16)
        this.pack()
        this.voice()
        Text('到「设置 → 系统 → 输入法」里打开幽默输入法，选「完整体验模式」，再选作当前输入法。')
          .fontSize(14)
          .fontColor(GREY)
        Button('设置')
          .onClick(() => this.getUIContext().getRouter().pushUrl({ url: 'pages/Settings' }))
          .id('open-settings')
        Text('试一试').fontSize(16).fontWeight(FontWeight.Medium)
        // what an app is told the field holds: not a word that is only its preview text. Above the
        // field: below it the keyboard covers it
        Row() {
          Text('App 收到：').fontSize(14).fontColor(GREY)
          Text(this.told).fontSize(14).fontColor(GREY).id('try-told')
        }
        // one field of each kind the keyboard treats apart: several lines, and those whose keys type themselves
        TextArea({ placeholder: '多行：打字，回车换行' }).height(96).id('try-lines')
          .onChange((value: string) => {
            this.told = value;
          })
        TextInput({ placeholder: '邮箱：字母和 . 原样' }).type(InputType.Email).id('try-email')
        TextInput({ placeholder: '网址' }).type(InputType.URL).id('try-url')
        TextInput({ placeholder: '数字' }).type(InputType.Number).id('try-number')
        // a UAT build's alone: fields no one above is, for KB-370, TB-352 and VO-82
        if (BuildProfile.DEBUG && BuildProfile.UAT) {
          UatFields()
        }
      }
      .padding(24)
      .width('100%')
      .alignItems(HorizontalAlign.Start)
    }
    .width('100%')
    .height('100%')
    .align(Alignment.Top)
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}

/** A UAT build's chat box (several lines, Return sends), one line that sends, one that searches, and the app emptying
 *  the chat box during a talk, with what each field reports in hilog. */
@ComponentV2
struct UatFields {
  @Local chat: string = '';
  private chatController: TextAreaController = new TextAreaController();

  build() {
    Column({ space: 8 }) {
      // above the chat box: the keyboard leaves it in sight
      Button('UAT 清空').focusable(false).id('uat-clear').onClick(() => {
        hilog.info(0x5970, 'youmo', 'uat clear');
        // a text set while the keyboard's preview shows is not taken: the controller's delete is, as an app's send
        this.chatController.deleteText();
        this.chat = '';
      })
      TextArea({ placeholder: '聊天：回车发送', text: this.chat, controller: this.chatController }).height(72)
        .enterKeyType(EnterKeyType.Send)
        .id('uat-chat')
        .onChange((value: string) => {
          this.chat = value;
          hilog.info(0x5970, 'youmo', 'uat chat: %{public}s', JSON.stringify(value));
        })
        .onTextSelectionChange((start: number, end: number) => {
          hilog.info(0x5970, 'youmo', 'uat chat sel %{public}d-%{public}d', start, end);
        })
        .onSubmit(() => {
          hilog.info(0x5970, 'youmo', 'uat chat SENT');
        })
      TextInput({ placeholder: '一行：回车发送' }).enterKeyType(EnterKeyType.Send).id('uat-send-line')
        .onSubmit(() => {
          hilog.info(0x5970, 'youmo', 'uat line SENT');
        })
      TextInput({ placeholder: '搜索：回车搜索' }).enterKeyType(EnterKeyType.Search).id('uat-search')
        .onSubmit(() => {
          hilog.info(0x5970, 'youmo', 'uat search SEARCHED');
        })
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }
}
