// 语音输入, as Android's VoiceSettingsFragment: the pack, the microphone's grant, how a talk starts and what it writes;
// greyed while the pack cannot run, a card saying why. The keyboard reads them at the next field it opens on.
import { common } from '@kit.AbilityKit';
import { audio } from '@kit.AudioKit';
import { fileIo as fs } from '@kit.CoreFileKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { router } from '@kit.ArkUI';
import { VoiceProbe, voicePackState, VoiceSpeed, voiceSpeedStop, voiceStartLine } from 'libyoumo_ohos.so';
import { DiagAsk, HOME_PAGE, VOICE_WRITING_PAGE } from '../common/InputMethods';
import { askMicrophone, micGranted } from '../common/Microphone';
import {
  HOLD_TALKS, Settings, SettingsStore, SPACE_LONG_PRESS, VOICE_END_MARK, VOICE_END_MARKS, VOICE_MARKS_AS_SPACES,
  VOICE_PAUSE, VOICE_SENSITIVITIES, VOICE_SENSITIVITY, Writer
} from '../common/Settings';
import { VOICE_IMPORTS, VoiceImports } from '../common/VoiceImports';
import { VOICE_LAST } from '../common/VoiceLast';
import { SPEED_IN_APP, SPEED_IN_KEYBOARD, speedOf, speedRows, speedSaid, STOPPED_LEFT, STOPPED_TALK } from '../common/VoiceSpeed';
import { askSpeed, speedHere, speedOfKeyboard } from '../common/VoiceSpeedCalls';
import { BLUE, Chevron, GREY, HINT_FILL, INSETS, MAX_WIDTH, PageBar } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const SILERO = 'voice/silero_vad.ort';
const SPEED_FIELD = 'voice-speed-field';

interface Titled {
  title: string;
  summary: string;
}

// the space's long press as this page offers it: the rest of Android's choices do nothing here
const HOLD_CHOICES: string[][] = [[HOLD_TALKS, '长按空格说话'], ['None', '长按空格不说话']];

function lastTalk(root: string): string {
  try {
    return fs.readTextSync(`${root}/${VOICE_LAST}`);
  } catch (e) {
    return '';
  }
}

@Entry
@ComponentV2
struct VoiceSettingsPage {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  @Local imports: VoiceImports = VOICE_IMPORTS;
  @Local packLine: string = '';
  // why the pack cannot run, empty when it can
  @Local card: string = '';
  @Local granted: boolean = false;
  // the keyboard's last talk in numbers (VoiceLast), empty before one
  @Local lastTalk: string = '';
  // opened from 关于 → 诊断: those two rows alone
  @Local diag: boolean = false;
  // 试一试: listening while on; the level and, per sensitivity, whether it heard speech since it began
  @Local probing: boolean = false;
  @Local probeLevel: number = 0;
  @Local probeHeard: boolean[] = [false, false, false];
  // 测速: what it is doing, empty while not on; the App's and the keyboard's answers so far, and why it stopped short
  @Local speeding: string = '';
  @Local speedApp: VoiceSpeed[] = [];
  @Local speedKeyboard: VoiceSpeed[] = [];
  @Local speedStopped: string = '';
  // the field's talk may still be to type into it: there until it is left
  @Local speedFieldKept: boolean = false;
  private speedFieldFocused: boolean = false;
  private speedRun: number = 0;
  private capturer: audio.AudioCapturer | undefined = undefined;
  private probeRun: number = 0;
  private probe?: VoiceProbe;

  aboutToAppear(): void {
    this.diag = (this.getUIContext().getRouter().getParams() as DiagAsk | undefined)?.diag === true;
    const store = SettingsStore.of(this.context(), Writer.APP);
    this.store = store;
    this.load();
    store.migrate().then(() => this.load()).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'voice: %{public}s', e.message));
  }

  onPageShow(): void {
    this.load();
  }

  // the App in the background too
  onPageHide(): void {
    this.stopProbe();
    this.leaveSpeed();
  }

  aboutToDisappear(): void {
    this.stopProbe();
    this.leaveSpeed();
    this.probe?.close();
    this.probe = undefined;
  }

  private leaveSpeed(): void {
    if (this.speeding.length > 0) {
      this.speedRun++;
      this.speeding = '';
      this.speedStopped = STOPPED_LEFT;
      voiceSpeedStop();
      askSpeed('');
    }
  }

  // the same work here and then in the keyboard, which is brought up for it
  private async startSpeed(): Promise<void> {
    const store = this.store;
    if (this.speeding.length > 0 || store === undefined || !store.shared) {
      return;
    }
    const run = ++this.speedRun;
    const gone = (): boolean => run !== this.speedRun;
    const root = store.dataFiles.path('.');
    this.stopProbe();
    this.speedApp = [];
    this.speedKeyboard = [];
    this.speedStopped = '';
    this.speedFieldKept = false;
    this.speeding = SPEED_IN_APP;
    // a talk just over leaves its models in the keyboard: two sets in memory would slow both
    askSpeed('');
    const focus = this.getUIContext().getFocusController();
    try {
      await speedHere(this.context().resourceManager, root, () => !gone(), (done: VoiceSpeed[]) => {
        this.speedApp = done;
      });
      if (gone()) {
        return;
      }
      this.speeding = SPEED_IN_KEYBOARD;
      // the field is drawn with the next frame
      await new Promise<void>((done: () => void) => {
        setTimeout(done, 300);
      });
      focus.requestFocus(SPEED_FIELD);
      const stopped = await speedOfKeyboard(root, `${Date.now()}`, gone, (said: string, done: VoiceSpeed[]) => {
        this.speeding = said;
        // assigned only when changed: each assignment renders the rows again
        if (done.length !== this.speedKeyboard.length) {
          this.speedKeyboard = done;
        }
      });
      if (!gone()) {
        this.speedStopped = stopped;
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'voice speed: %{public}s', (e as Error).message);
      if (!gone()) {
        this.speedStopped = `App 里没测成：${(e as Error).message}`;
      }
    }
    if (!gone()) {
      this.speedFieldKept = this.speedStopped === STOPPED_TALK && this.speedFieldFocused;
      if (!this.speedFieldKept) {
        focus.clearFocus();
      }
      this.speeding = '';
      askSpeed('');
    }
  }

  private speedSummary(): string {
    if (this.speeding.length > 0) {
      return this.speeding;
    }
    if (this.speedStopped.length > 0) {
      return this.speedStopped;
    }
    // the row is greyed then, and 诊断 has no card above it to say why
    if (this.card.length > 0) {
      return this.card;
    }
    return this.speedKeyboard.length > 0 ? '测完了：把「上次识别」和下面的表截在一张图里发给我们' :
      '语音慢时用：同一段录音在 App 和键盘里各识别几遍，一般 1 分钟，慢的手机最多 3 分钟';
  }

  private async startProbe(): Promise<void> {
    const run = ++this.probeRun;
    if (!micGranted() && !(await askMicrophone(this.context()))) {
      this.getUIContext().getPromptAction().showToast({ message: '要先允许使用麦克风才能试' });
      return;
    }
    if (run !== this.probeRun) {
      return;
    }
    let probe = this.probe;
    if (probe === undefined) {
      try {
        const silero = this.context().resourceManager.getRawFileContentSync(SILERO);
        probe = new VoiceProbe(silero.buffer.slice(silero.byteOffset, silero.byteOffset + silero.byteLength) as ArrayBuffer);
        this.probe = probe;
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'voice probe: no silero: %{public}s', JSON.stringify(e));
        this.getUIContext().getPromptAction().showToast({ message: '试一试用的模型读不出来' });
        return;
      }
    }
    probe.restart();
    const live = probe;
    this.probing = true;
    this.probeLevel = 0;
    this.probeHeard = [false, false, false];
    try {
      const capturer = await audio.createAudioCapturer({
        streamInfo: {
          samplingRate: audio.AudioSamplingRate.SAMPLE_RATE_16000,
          channels: audio.AudioChannel.CHANNEL_1,
          sampleFormat: audio.AudioSampleFormat.SAMPLE_FORMAT_S16LE,
          encodingType: audio.AudioEncodingType.ENCODING_TYPE_RAW
        },
        capturerInfo: { source: audio.SourceType.SOURCE_TYPE_VOICE_RECOGNITION, capturerFlags: 0 }
      });
      if (run !== this.probeRun) {
        capturer.release().catch(() => {});
        return;
      }
      this.capturer = capturer;
      capturer.on('readData', (buffer: ArrayBuffer) => {
        if (run !== this.probeRun) {
          return;
        }
        const state = live.pcm(buffer);
        // assigned only when changed: each assignment renders the rows again, ten times a second
        if (state.level !== this.probeLevel) {
          this.probeLevel = state.level;
        }
        if (state.heard.some((h: boolean, i: number) => h !== this.probeHeard[i])) {
          this.probeHeard = state.heard;
        }
      });
      // a call taking the microphone: stopped and said, not left showing 停止 with the level frozen (Android's too)
      capturer.on('audioInterrupt', (e: audio.InterruptEvent) => {
        if (run === this.probeRun &&
          (e.hintType === audio.InterruptHint.INTERRUPT_HINT_PAUSE || e.hintType === audio.InterruptHint.INTERRUPT_HINT_STOP)) {
          this.stopProbe();
          this.getUIContext().getPromptAction().showToast({ message: '麦克风停了：点开始再试一次' });
        }
      });
      await capturer.start();
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'voice probe: %{public}s', JSON.stringify(e));
      this.stopProbe();
      this.getUIContext().getPromptAction().showToast({ message: '麦克风打不开' });
    }
  }

  private stopProbe(): void {
    this.probeRun++;
    this.probing = false;
    const capturer = this.capturer;
    this.capturer = undefined;
    if (capturer !== undefined) {
      capturer.off('readData');
      capturer.off('audioInterrupt');
      capturer.stop().catch(() => {}).finally(() => capturer.release().catch(() => {}));
    }
  }

  @Monitor('imports.packs')
  packsChanged(): void {
    // a pack going while it listens: the page greys, the try stops with it
    this.stopProbe();
    this.load();
  }

  private context(): common.UIAbilityContext {
    return this.getUIContext().getHostContext() as common.UIAbilityContext;
  }

  private load(): void {
    const store = this.store;
    this.s = store?.read() ?? this.s;
    this.granted = micGranted();
    if (store === undefined || !store.dataReady || !store.shared) {
      this.packLine = store?.dataReady === true ? '读不到和键盘共用的数据目录，导入不了语音包' : '语音包现在读不了';
      this.card = this.packLine;
      return;
    }
    this.lastTalk = lastTalk(store.dataFiles.path('.'));
    try {
      const p = voicePackState(store.dataFiles.path('.'));
      this.packLine = p.line;
      this.card = this.imports.running ? '正在导入资源包…' : p.tip;
    } catch (e) {
      this.packLine = `语音包现在读不了：${(e as Error).message}`;
      this.card = this.packLine;
    }
  }

  private put(key: string, value: preferences.ValueType): void {
    this.store?.put(key, value).catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'voice settings: %{public}s', e.message);
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    }).finally(() => this.load());
  }

  private sensitivity(): string[] {
    return VOICE_SENSITIVITIES.find((m: string[]) => m[0] === this.s.voiceSensitivity) ?? VOICE_SENSITIVITIES[0];
  }

  private home(): void {
    this.getUIContext().getRouter().pushUrl({ url: HOME_PAGE }, router.RouterMode.Single)
      .catch((e: Error) => hilog.error(DOMAIN, TAG, 'page: %{public}s', e.message));
  }

  // one object, so ArkUI passes it by reference and a changed summary redraws
  @Builder
  titled(t: Titled) {
    Column({ space: 2 }) {
      Text(t.title).fontSize(16)
      if (t.summary.length > 0) {
        Text(t.summary).fontSize(13).fontColor(GREY)
      }
    }
    .alignItems(HorizontalAlign.Start)
    .layoutWeight(1)
  }

  @Builder
  section(title: string) {
    Text(title).fontSize(14).fontColor(BLUE).margin({ top: 16, bottom: 4 })
  }

  // 关于 → 诊断: the keyboard's last talk in numbers and 测速, for a report of slow voice
  @Builder
  diagnostics() {
    Row() {
      this.titled({
        title: '上次识别',
        summary: this.lastTalk.length > 0 ? this.lastTalk : '还没在键盘上说过话；说一次再回来看。语音慢时，可以把这一页截图发给我们'
      })
    }
    .width('100%')
    .padding({ top: 10, bottom: 10 })
    .onClick(() => this.load())
    .id('voice-last')
    Column({ space: 6 }) {
      Row({ space: 12 }) {
        this.titled({ title: '测速', summary: this.speedSummary() })
        Button('开始').enabled(this.speeding.length === 0).onClick(() => this.startSpeed()).id('voice-speed')
      }
      .width('100%')
      if (this.speedApp.length > 0) {
        ForEach(speedRows(this.speedApp, this.speedKeyboard), (row: string[], r: number) => {
          Row() {
            ForEach(row, (cell: string, i: number) => {
              Text(cell).fontSize(12).maxLines(1).layoutWeight(i === 0 ? 6 : 2)
                .textAlign(i === 0 ? TextAlign.Start : TextAlign.End)
                .fontColor($r(r === 0 ? 'sys.color.font_secondary' : 'sys.color.font_primary'))
            }, (cell: string, i: number) => `${i}-${cell}`)
          }
          .width('100%')
        }, (row: string[]) => row.join('|'))
        ForEach([speedOf(this.speedApp), speedSaid('App', this.speedApp), speedSaid('键盘', this.speedKeyboard)]
          .filter((said: string) => said.length > 0), (said: string) => {
          Text(said).fontSize(12).fontColor($r('sys.color.font_secondary'))
        }, (said: string) => said)
      }
      if ((this.speeding.length > 0 || this.speedFieldKept) && this.speedApp.length > 0) {
        TextInput({ placeholder: this.speeding.length > 0 ? '键盘要开着才能测' : '' }).fontSize(13).height(36)
          .id(SPEED_FIELD).onFocus(() => {
            this.speedFieldFocused = true;
          }).onBlur(() => {
            this.speedFieldFocused = false;
            this.speedFieldKept = false;
          })
      }
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
    .padding({ top: 10, bottom: 10 })
    .enabled(this.card.length === 0)
    .opacity(this.card.length === 0 ? 1 : 0.4)
    .id('voice-speed-row')
  }

  build() {
    Column() {
      PageBar({ title: this.diag ? '诊断' : '语音输入' })
      Scroll() {
        Column() {
          if (this.diag) {
            this.diagnostics()
          } else {
            if (this.card.length > 0) {
              Column({ space: 8 }) {
                Text(this.card).fontSize(15).id('voice-card-said')
                Button('去首页导入').onClick(() => this.home()).id('voice-card-import')
              }
              .alignItems(HorizontalAlign.Start)
              .width('100%')
              .padding(12)
              .borderRadius(8)
              .backgroundColor(HINT_FILL)
              .id('voice-card')
            }
            Row() {
              this.titled({ title: '语音包', summary: this.packLine })
              Chevron()
            }
            .width('100%')
            .padding({ top: 10, bottom: 10 })
            .onClick(() => this.home())
            .id('voice-engine')
            Row() {
              this.titled({ title: '允许使用麦克风', summary: this.granted ? '已允许' : '键盘里的语音输入要用；只在 App 里能允许' })
            }
            .width('100%')
            .padding({ top: 10, bottom: 10 })
            .onClick(() => askMicrophone(this.context()).then(() => this.load()))
            .id('settings-microphone')

            this.section('说话')
            Row({ space: 12 }) {
              this.titled({ title: '怎么开始说话', summary: voiceStartLine(this.s.holdTalks, this.s.toolbar) })
              Select(HOLD_CHOICES.map((c: string[]) => { const o: SelectOption = { value: c[1] }; return o; }))
                .selected(this.s.holdTalks ? 0 : 1)
                .value(HOLD_CHOICES[this.s.holdTalks ? 0 : 1][1])
                .onSelect((i: number) => this.put(SPACE_LONG_PRESS, HOLD_CHOICES[i][0]))
                .id('voice-how-to-talk')
            }
            .width('100%')
            .padding({ top: 10, bottom: 10 })
            Row({ space: 12 }) {
              this.titled({ title: '说话时暂停播放', summary: '说话时其他应用的音乐、视频暂停，说完继续' })
              Toggle({ type: ToggleType.Switch, isOn: this.s.voicePause })
                .onChange((on: boolean) => {
                  if (on !== this.s.voicePause) {
                    this.put(VOICE_PAUSE, on);
                  }
                })
                .id('voice-pause-playback')
            }
            .width('100%')
            .padding({ top: 10, bottom: 10 })
            .enabled(this.card.length === 0)
            .opacity(this.card.length === 0 ? 1 : 0.4)
            Row({ space: 12 }) {
              this.titled({ title: '灵敏度', summary: this.sensitivity()[2] })
              Select(VOICE_SENSITIVITIES.map((c: string[]) => { const o: SelectOption = { value: c[1] }; return o; }))
                .selected(Math.max(0, VOICE_SENSITIVITIES.findIndex((m: string[]) => m[0] === this.s.voiceSensitivity)))
                .value(this.sensitivity()[1])
                .onSelect((i: number) => this.put(VOICE_SENSITIVITY, VOICE_SENSITIVITIES[i][0]))
                .id('voice-sensitivity')
            }
            .width('100%')
            .padding({ top: 10, bottom: 10 })
            .enabled(this.card.length === 0)
            .opacity(this.card.length === 0 ? 1 : 0.4)
            Column({ space: 6 }) {
              Row({ space: 12 }) {
                this.titled({ title: '试一试灵敏度', summary: this.probing ? '像平常一样对着手机说一句（小声也行）' : '对着手机说一句，看每一档能不能听到' })
                Button(this.probing ? '停止' : '开始')
                  .onClick(() => this.probing ? this.stopProbe() : this.startProbe())
                  .id('voice-sensitivity-test')
              }
              .width('100%')
              if (this.probing) {
                Progress({ value: Math.round(this.probeLevel * 100), total: 100, type: ProgressType.Linear }).width('100%')
                  .id('voice-probe-level')
                ForEach(VOICE_SENSITIVITIES, (c: string[], i: number) => {
                  Text(`${c[1]}${this.probeHeard[i] ? ' · 听到了' : ''}`)
                    .fontSize(14)
                    .fontWeight(c[0] === this.s.voiceSensitivity ? FontWeight.Bold : FontWeight.Normal)
                    .onClick(() => this.put(VOICE_SENSITIVITY, c[0]))
                    .id(`voice-probe-${c[0]}`)
                }, (c: string[], i: number) => `${c[0]}-${this.probeHeard[i]}-${c[0] === this.s.voiceSensitivity}`)
              }
            }
            .alignItems(HorizontalAlign.Start)
            .width('100%')
            .padding({ top: 10, bottom: 10 })
            .enabled(this.card.length === 0)
            .opacity(this.card.length === 0 ? 1 : 0.4)

            this.section('写出来的字')
            Row({ space: 12 }) {
              this.titled({ title: '句末句号', summary: this.s.voiceMarksAsSpaces ? '开着「标点换成空格」时句末什么都不加' :
                (VOICE_END_MARKS.find((m: string[]) => m[0] === this.s.voiceEndMark) ?? VOICE_END_MARKS[0])[2] })
              Select(VOICE_END_MARKS.map((c: string[]) => { const o: SelectOption = { value: c[1] }; return o; }))
                .selected(Math.max(0, VOICE_END_MARKS.findIndex((m: string[]) => m[0] === this.s.voiceEndMark)))
                .value((VOICE_END_MARKS.find((m: string[]) => m[0] === this.s.voiceEndMark) ?? VOICE_END_MARKS[0])[1])
                .onSelect((i: number) => this.put(VOICE_END_MARK, VOICE_END_MARKS[i][0]))
                .id('voice-end-mark')
            }
            .width('100%')
            .padding({ top: 10, bottom: 10 })
            .enabled(this.card.length === 0 && !this.s.voiceMarksAsSpaces)
            .opacity(this.card.length === 0 && !this.s.voiceMarksAsSpaces ? 1 : 0.4)
            Row({ space: 12 }) {
              this.titled({ title: '标点换成空格', summary: '逗号、句号、问号这些都换成一个空格，句末不加标点' })
              Toggle({ type: ToggleType.Switch, isOn: this.s.voiceMarksAsSpaces })
                .onChange((on: boolean) => {
                  if (on !== this.s.voiceMarksAsSpaces) {
                    this.put(VOICE_MARKS_AS_SPACES, on);
                  }
                })
                .id('voice-marks-as-spaces')
            }
            .width('100%')
            .padding({ top: 10, bottom: 10 })
            .enabled(this.card.length === 0)
            .opacity(this.card.length === 0 ? 1 : 0.4)
            Row() {
              this.titled({ title: '语音写法', summary: '语音写出来的字换个写法：单位写成符号，或你定的「说法 → 写法」' })
              Chevron()
            }
            .width('100%')
            .padding({ top: 10, bottom: 10 })
            .enabled(this.card.length === 0)
            .opacity(this.card.length === 0 ? 1 : 0.4)
            .onClick(() => this.getUIContext().getRouter().pushUrl({ url: VOICE_WRITING_PAGE }))
            .id('voice-writing')
          }
        }
        .alignItems(HorizontalAlign.Start)
        .padding(24)
        .width('100%')
      }
      .align(Alignment.Top)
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
