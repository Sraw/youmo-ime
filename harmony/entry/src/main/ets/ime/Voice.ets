// Voice input, tapped (Android's VoiceTapOverlay) or the space held (VoiceHoldOverlay): the microphone opened here, its
// samples to the Rust talk (libyoumo_ohos.so's Voice), and what the talk says to do done on the field, the layer over
// the keys and the notice bar.
import { audio } from '@kit.AudioKit';
import { deviceInfo } from '@kit.BasicServicesKit';
import { fileIo as fs, statfs } from '@kit.CoreFileKit';
import { inputMethodEngine } from '@kit.IMEKit';
import { resourceManager } from '@kit.LocalizationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import BuildProfile from 'BuildProfile';
import { Voice, voiceImport, VoiceImported, voicePackState, voiceStamp, voiceSweep, VoiceTalk, VoiceTurn } from 'libyoumo_ohos.so';
import { HOME_PAGE } from '../common/InputMethods';
import { micGranted } from '../common/Microphone';
import { VoiceHeld } from '../common/VoiceHeld';
import { Typing, VoiceHooks } from './Typing';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const SILERO = 'voice/silero_vad.ort';
// the tests' recording in place of the microphone (UatReset's voice-clip), in a UAT build alone
const UAT_CLIP = 'uat-voice.wav';
const OWN_PACK = 'voice/pack.youmopack';
const OWN_CLIP = 'voice/clip.wav';
const IMPORTING = '正在导入资源包…';
const NO_PACK = '导入语音包后才能使用语音输入';
// in the keyboard's own files: another phone's (a restored backup) would be wrong here
const CALIBRATION = 'voice-calibration.txt';
const UNREADABLE = '语音写法读取失败：这次说话没用上你定的写法，文件原样留着';
const NO_PERMISSION = '先在幽默输入法 App 里允许麦克风';
const BASIC_MODE = '基础模式下系统不让输入法录音，要用语音请在系统设置里把幽默输入法切到完整模式';
// the voice's own side did not start (silero, the native library): not the microphone's fault
const NO_ENGINE = '语音模型载入失败';
const HINT = '点这里或麦克风 结束';
const HOLD_HINT = '松开 上屏 · 上滑 取消';
const HOLD_CANCEL = '松开手指，取消输入';
// VoiceHoldOverlay's CANCEL_SHARE: sliding up this much of the keys' height drops what was said
export const CANCEL_SHARE = 0.25;

/** The layer over the keys while a talk is on. */
@ObservedV2
export class VoiceShown {
  @Trace on: boolean = false;
  @Trace status: string = '';
  @Trace heard: string = '';
  @Trace level: number = 0;
  // the space held; slid up into the cancel zone
  @Trace hold: boolean = false;
  @Trace cancelling: boolean = false;
}

export const VOICE_SHOWN: VoiceShown = new VoiceShown();

class VoiceInput {
  private voice: Voice | undefined = undefined;
  private capturer: audio.AudioCapturer | undefined = undefined;
  private session: audio.AudioSessionManager | undefined = undefined;
  // the session's activations and deactivations one after another, in the order asked: a deactivation run before its
  // activation ends would leave other apps paused
  private sessionCalls: Promise<void> = Promise.resolve();
  // a talk's microphone being opened: a stop meanwhile closes it once open
  private opening: number = 0;
  // the voice pack's stamp as last looked at, and whether it was ready then
  private stamp: string | undefined = undefined;
  private ready: boolean = false;
  // 语音写法's generation whose failure to read was told
  private unreadTold: number = -1;
  private held: VoiceHeld = new VoiceHeld();
  // the lift's time, for the log's measure of what follows it; 0 for none
  private liftedAt: number = 0;

  /** The bar's microphone (or a swipe's): a talk begins, or the one on ends. While the space is held, nothing. */
  tap(): void {
    if (this.voice?.talking()) {
      this.voice.press('mic');
      return;
    }
    this.begin(0);
  }

  /** The layer over the keys tapped; once a held space is let go, a press that cuts the tail short. */
  mask(): void {
    this.voice?.press(this.voice.holding() ? 'again' : 'mask');
  }

  /** At a field's start: another pack, or none, in place lets go of the models kept for the old one (PackWatch). */
  fieldStarted(): void {
    const root = Typing.voiceRoot();
    if (root === undefined) {
      return;
    }
    try {
      const stamp = voiceStamp(root);
      // during a talk the models are in use: the change is taken up at the next field after it
      if (stamp === this.stamp || this.voice?.talking()) {
        return;
      }
      const before = this.stamp;
      this.stamp = stamp;
      this.ready = voicePackState(root).state === 'ready';
      if (before !== undefined && this.voice !== undefined) {
        this.voice.letGo();
        // the generation it read is no one's now
        voiceSweep(root);
      }
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'voice pack: %{public}s', (e as Error).message);
    }
  }

  /** SpaceLongPressBehavior.talks: the long press is the talk's only with a pack to talk with, outside a password. */
  spaceTalks(): boolean {
    return Typing.voiceSettings().holdTalks && this.ready && !Typing.inPassword();
  }

  /** The space held long: a talk till it is let go, [cancelPx] up from where it went down dropping it. */
  hold(cancelPx: number): boolean {
    if (this.voice?.talking()) {
      return false;
    }
    this.begin(Math.max(1, cancelPx));
    return this.voice?.holding() ?? false;
  }

  holding(): boolean {
    return this.voice?.holding() ?? false;
  }

  /** The held finger [dy] px from where it went down, up negative. */
  holdMoved(dy: number): void {
    const zone = this.voice?.holdMoved(dy) ?? -1;
    if (zone >= 0) {
      VOICE_SHOWN.cancelling = zone === 1;
      VOICE_SHOWN.status = zone === 1 ? HOLD_CANCEL : HOLD_HINT;
    }
  }

  /** The held space let go; [cancelled]: the system took the touch, and nothing is typed. */
  lift(cancelled: boolean): void {
    this.voice?.press(cancelled ? 'dropped' : 'lift');
    if (!(this.voice?.talking() ?? false)) {
      this.ended('');
      return;
    }
    if (!cancelled) {
      this.liftedAt = Date.now();
      VOICE_SHOWN.status = this.held.lift();
      VOICE_SHOWN.cancelling = false;
      VOICE_SHOWN.level = 0;
    }
  }

  /** Another key pressed after the lift. */
  pressedAgain(): void {
    if (this.voice?.holding()) {
      this.voice.press('again');
    }
  }

  /** The cursor moved during a talk: what it composed in the preview [gone] with the field's text, else taken away. */
  taken(gone: boolean): void {
    this.voice?.taken(gone ? 'gone' : 'away');
  }

  /** The field started again, or changed, during a talk: [same] the one it began in, [owns] its preview still the talk's. */
  fieldChanged(same: boolean, owns: boolean): void {
    if (this.voice?.talking()) {
      this.voice.field(same, Typing.inPassword(), owns);
    }
  }

  talking(): boolean {
    return this.voice?.talking() ?? false;
  }

  /** Another of the bar's buttons, the candidates: they act as usual and the talk types what it has. */
  outside(): void {
    if (this.voice?.talking()) {
      this.voice.press('outside');
    }
  }

  /** The keyboard hidden, the field kept. */
  hidden(): void {
    if (this.voice?.talking()) {
      this.voice.press('hidden');
    }
  }

  /** The field about to go: what shows typed into it before it is let go, as Android's `leave()`; the run's commit
   *  waited for a while, else the preview as it stands. */
  inputEnded(): void {
    const voice = this.voice;
    if (voice === undefined || !voice.talking()) {
      return;
    }
    let dropped = false;
    for (const t of voice.leave(Typing.voiceEngine())) {
      if (t.kind === 'dropped') {
        dropped = true;
      } else {
        this.apply(t);
      }
    }
    Typing.voiceLeave(!dropped);
    if (!voice.talking()) {
      this.ended('');
    }
  }

  private made(): Voice | undefined {
    if (this.voice !== undefined) {
      return this.voice;
    }
    const resources = Typing.resourcesOf();
    if (resources === undefined) {
      return undefined;
    }
    try {
      const silero = resources.getRawFileContentSync(SILERO);
      const bytes = silero.buffer.slice(silero.byteOffset, silero.byteOffset + silero.byteLength) as ArrayBuffer;
      const device = `${deviceInfo.productModel} ${deviceInfo.displayVersion}`;
      this.voice = new Voice(bytes, () => this.turns(), `${Typing.filesOf()}/${CALIBRATION}`, device);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'voice: %{public}s', (e as Error).message);
    }
    return this.voice;
  }

  // [hold]: the held space's cancel distance in px, 0 for a tap
  private begin(hold: number): void {
    if (Typing.inPassword()) {
      return;
    }
    const root = Typing.voiceRoot();
    if (root === undefined) {
      Typing.tell(NO_PACK);
      return;
    }
    const pack = voicePackState(root);
    if (pack.state !== 'ready') {
      if (pack.state !== 'missing' || !this.importOwn(root)) {
        // an update of the app is not to be had there
        if (pack.state === 'needsNewerApp') {
          Typing.tell(pack.tip);
        } else {
          Typing.tell(pack.tip, () => Typing.openApp(HOME_PAGE), '去导入');
        }
      }
      return;
    }
    const clip = BuildProfile.DEBUG && BuildProfile.UAT ? this.uatClip(root) : '';
    const clipped = clip.length > 0;
    if (!clipped && basicMode()) {
      Typing.tell(BASIC_MODE);
      return;
    }
    if (!clipped && !micGranted()) {
      Typing.tell(NO_PERMISSION, () => Typing.openApp(HOME_PAGE), '去允许');
      return;
    }
    const voice = this.made();
    if (voice === undefined) {
      Typing.tell(NO_ENGINE);
      return;
    }
    const settings = Typing.voiceSettings();
    const talk: VoiceTalk = {
      endMark: settings.voiceEndMark,
      sensitivity: settings.voiceSensitivity,
      marksAsSpaces: settings.voiceMarksAsSpaces,
      unitSymbols: settings.voiceUnitSymbols,
      writing: settings.voiceWritingOk ? settings.voiceWriting : '',
      habits: settings.useHabits,
      hold: hold
    };
    try {
      if (!voice.begin(Typing.voiceEngine(), root, Typing.voiceField(), true, talk)) {
        Typing.tell(NO_PACK);
        return;
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'voice begin: %{public}s', (e as Error).message);
      Typing.tell(NO_ENGINE);
      return;
    }
    const hooks: VoiceHooks = {
      field: '',
      restarted: (same: boolean, owns: boolean) => this.fieldChanged(same, owns),
      taken: (gone: boolean) => this.taken(gone)
    };
    Typing.voiceBegan(hooks);
    this.held.began(hold > 0);
    this.liftedAt = 0;
    const note = voice.note();
    if (!settings.voiceWritingOk && settings.voiceWritingGen !== this.unreadTold) {
      this.unreadTold = settings.voiceWritingGen;
      Typing.tell(UNREADABLE);
    } else if (note.length > 0) {
      Typing.tell(note);
    }
    VOICE_SHOWN.heard = '';
    VOICE_SHOWN.level = 0;
    VOICE_SHOWN.hold = hold > 0;
    VOICE_SHOWN.cancelling = false;
    VOICE_SHOWN.status = hold > 0 ? HOLD_HINT : '准备中…';
    VOICE_SHOWN.on = true;
    if (clipped) {
      hilog.info(DOMAIN, TAG, 'voice: the UAT recording in place of the microphone');
      voice.clip(clip);
    } else {
      this.listen(voice);
    }
  }

  // a debug HAP's voice pack (build-hap.sh's VOICE_PACK), for an install without the data group: unpacked into the
  // keyboard's own files, then the talk begins
  private importOwn(root: string): boolean {
    const resources = Typing.resourcesOf();
    if (!BuildProfile.DEBUG || resources === undefined) {
      return false;
    }
    let raw: resourceManager.RawFileDescriptor;
    try {
      raw = resources.getRawFdSync(OWN_PACK);
    } catch (e) {
      return false;
    }
    Typing.tell(IMPORTING);
    voiceImport(raw.fd, raw.offset, raw.length, root, statfs.getFreeSizeSync(root)).then((done: VoiceImported) => {
      hilog.info(DOMAIN, TAG, 'voice: the HAP\'s pack: %{public}d %{public}s', done.version, done.said);
      if (done.version > 0) {
        this.fieldStarted();
        this.begin(0);
      } else {
        Typing.tell(done.said);
      }
    }).catch((e: Error) => hilog.error(DOMAIN, TAG, 'voice: the HAP\'s pack: %{public}s', e.message))
      .finally(() => resources.closeRawFdSync(OWN_PACK));
    return true;
  }

  // the group's recording (UatReset's voice-clip), else a UAT HAP's own (build-hap.sh's VOICE_CLIP); '' for none
  private uatClip(root: string): string {
    const clip = `${root}/${UAT_CLIP}`;
    if (fs.accessSync(clip)) {
      return clip;
    }
    try {
      const bytes = Typing.resourcesOf()?.getRawFileContentSync(OWN_CLIP);
      if (bytes === undefined) {
        return '';
      }
      const f = fs.openSync(clip, fs.OpenMode.CREATE | fs.OpenMode.WRITE_ONLY | fs.OpenMode.TRUNC);
      try {
        fs.writeSync(f.fd, bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer);
      } finally {
        fs.closeSync(f);
      }
      return clip;
    } catch (e) {
      return '';
    }
  }

  private async listen(voice: Voice): Promise<void> {
    const opening = ++this.opening;
    const options: audio.AudioCapturerOptions = {
      streamInfo: {
        samplingRate: audio.AudioSamplingRate.SAMPLE_RATE_16000,
        channels: audio.AudioChannel.CHANNEL_1,
        sampleFormat: audio.AudioSampleFormat.SAMPLE_FORMAT_S16LE,
        encodingType: audio.AudioEncodingType.ENCODING_TYPE_RAW
      },
      capturerInfo: { source: audio.SourceType.SOURCE_TYPE_VOICE_RECOGNITION, capturerFlags: 0 }
    };
    try {
      const capturer = await audio.createAudioCapturer(options);
      if (opening !== this.opening) {
        capturer.release().catch(() => {});
        return;
      }
      this.capturer = capturer;
      const opened = Date.now();
      let first = true;
      capturer.on('readData', (buffer: ArrayBuffer) => {
        if (opening !== this.opening) {
          return;
        }
        if (first) {
          // how long the microphone takes to hear, on a phone
          first = false;
          hilog.info(DOMAIN, TAG, 'voice microphone: first read in %{public}d ms', Date.now() - opened);
        }
        voice.pcm(buffer);
      });
      // a call, an alarm: what comes next is not speech
      capturer.on('audioInterrupt', (e: audio.InterruptEvent) => {
        if (opening === this.opening &&
          (e.hintType === audio.InterruptHint.INTERRUPT_HINT_PAUSE || e.hintType === audio.InterruptHint.INTERRUPT_HINT_STOP)) {
          voice.press('interrupted');
        }
      });
      if (Typing.voiceSettings().voicePause) {
        this.pausePlayback();
      }
      await capturer.start();
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'voice microphone: %{public}s', JSON.stringify(e));
      // a microphone given up already (the talk ended, another one opening): not this talk's to close
      if (opening !== this.opening) {
        return;
      }
      this.closeMicrophone();
      voice.noMicrophone();
    }
  }

  // Android's 说话时暂停播放: other apps' playback paused while the talk listens
  private pausePlayback(): void {
    try {
      const session = audio.getAudioManager().getSessionManager();
      this.session = session;
      this.sessionCalls = this.sessionCalls
        .then(() => session.activateAudioSession({ concurrencyMode: audio.AudioConcurrencyMode.CONCURRENCY_PAUSE_OTHERS }))
        .catch((e: Error) => hilog.warn(DOMAIN, TAG, 'voice session: %{public}s', JSON.stringify(e)));
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'voice session: %{public}s', JSON.stringify(e));
    }
  }

  private closeMicrophone(): void {
    this.opening++;
    const capturer = this.capturer;
    this.capturer = undefined;
    if (capturer !== undefined) {
      capturer.off('readData');
      capturer.off('audioInterrupt');
      capturer.stop().catch(() => {}).finally(() => capturer.release().catch(() => {}));
    }
    const session = this.session;
    this.session = undefined;
    if (session !== undefined) {
      this.sessionCalls = this.sessionCalls.then(() => session.deactivateAudioSession()).catch(() => {});
    }
  }

  private turns(): void {
    const voice = this.voice;
    if (voice === undefined) {
      return;
    }
    for (const t of voice.turn(Typing.voiceEngine())) {
      this.apply(t);
    }
  }

  // the layer gone and the microphone closed, [said] on the notice bar
  private ended(said: string): void {
    if (this.liftedAt > 0) {
      // with the run's own numbers (voice timing, voice talk), where a phone's wait after the lift went
      hilog.info(DOMAIN, TAG, 'voice: the lift to the end in %{public}d ms', Date.now() - this.liftedAt);
      this.liftedAt = 0;
    }
    this.closeMicrophone();
    VOICE_SHOWN.on = false;
    VOICE_SHOWN.hold = false;
    // a dropped talk ends with no turn of its own for the preview, which would stay and be typed with the next one
    Typing.voiceCommit('');
    Typing.voiceEnded();
    if (said.length > 0) {
      Typing.tell(said);
    }
  }

  private apply(t: VoiceTurn): void {
    if (t.kind === 'status') {
      const line = this.held.status(t.text);
      if (line !== undefined) {
        VOICE_SHOWN.status = line;
      }
    } else if (t.kind === 'show') {
      VOICE_SHOWN.heard = t.text;
    } else if (t.kind === 'level') {
      const level = this.held.level(t.level);
      if (level !== undefined) {
        VOICE_SHOWN.level = level;
      }
    } else if (t.kind === 'compose') {
      Typing.voiceCompose(t.text, t.composing);
    } else if (t.kind === 'commit') {
      hilog.info(DOMAIN, TAG, 'voice committed %{public}d characters', t.text.length);
      Typing.voiceCommit(t.text);
    } else if (t.kind === 'stopMic') {
      this.closeMicrophone();
    } else if (t.kind === 'end') {
      this.ended(t.text);
    }
  }
}

function basicMode(): boolean {
  try {
    return inputMethodEngine.getInputMethodAbility().getSecurityMode() === inputMethodEngine.SecurityMode.BASIC;
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'security mode: %{public}s', JSON.stringify(e));
    return false;
  }
}


export const VOICE: VoiceInput = new VoiceInput();

/** Over the keys while a talk is on: what is heard, the wave, the status and how to end it. */
@ComponentV2
export struct VoiceLayer {
  @Param colors: Record<string, number> = {};
  @Local shown: VoiceShown = VOICE_SHOWN;

  private color(name: string): string {
    const argb = this.colors[name] ?? 0xFF808080;
    return `#${(argb >>> 0).toString(16).padStart(8, '0')}`;
  }

  build() {
    Column({ space: 12 }) {
      Text(this.shown.heard)
        .fontSize(20)
        .fontColor(this.color('keyText'))
        .maxLines(4)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .width('100%')
        .layoutWeight(1)
        .id('voice-heard')
      Row({ space: 4 }) {
        ForEach([0.5, 0.8, 1, 0.8, 0.5], (k: number, i: number) => {
          Column()
            .width(6)
            .height(8 + 40 * k * Math.min(1, this.shown.level))
            .borderRadius(3)
            .backgroundColor(this.color('accentKey'))
        }, (k: number, i: number) => `${i}`)
      }
      .height(48)
      .justifyContent(FlexAlign.Center)
      Text(this.shown.status)
        .fontSize(16)
        .fontColor(this.shown.cancelling ? '#CF222E' : this.color('keyText'))
        .id('voice-status')
      if (!this.shown.hold) {
        Text(HINT)
          .fontSize(13)
          .fontColor(this.color('altKeyText'))
      }
    }
    .width('100%')
    .height('100%')
    .padding(16)
    .backgroundColor(this.color('keyboard'))
    .onClick(() => VOICE.mask())
    .id('voice-layer')
  }
}
