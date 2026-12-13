// Voice input, tap to talk (Android's VoiceTapOverlay): the microphone opened here, its samples to the Rust talk
// (libyoumo_ohos.so's Voice), and what the talk says to do done on the field, the layer over the keys and the notice bar.
import { abilityAccessCtrl, bundleManager } from '@kit.AbilityKit';
import { audio } from '@kit.AudioKit';
import { fileIo as fs, statfs } from '@kit.CoreFileKit';
import { inputMethodEngine } from '@kit.IMEKit';
import { resourceManager } from '@kit.LocalizationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import BuildProfile from 'BuildProfile';
import { Voice, voiceImport, VoiceImported, voicePack, VoiceTurn } from 'libyoumo_ohos.so';
import { SETTINGS_PAGE } from '../common/InputMethods';
import { Typing } from './Typing';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const MICROPHONE = 'ohos.permission.MICROPHONE';
const SILERO = 'voice/silero_vad.ort';
// the tests' recording in place of the microphone (UatReset's voice-clip), in a UAT build alone
const UAT_CLIP = 'uat-voice.wav';
const OWN_PACK = 'voice/pack.youmopack';
const OWN_CLIP = 'voice/clip.wav';
const IMPORTING = '正在导入资源包…';
const NO_PACK = '导入语音包后才能使用语音输入';
const NO_PERMISSION = '先在幽默输入法 App 里允许麦克风';
const BASIC_MODE = '基础模式下系统不让输入法录音，要用语音请在系统设置里把幽默输入法切到完整模式';
const NO_MICROPHONE = '无法使用麦克风';
const HINT = '点这里或麦克风 结束';

/** The layer over the keys while a talk is on. */
@ObservedV2
export class VoiceShown {
  @Trace on: boolean = false;
  @Trace status: string = '';
  @Trace heard: string = '';
  @Trace level: number = 0;
}

export const VOICE_SHOWN: VoiceShown = new VoiceShown();

class VoiceInput {
  private voice: Voice | undefined = undefined;
  private capturer: audio.AudioCapturer | undefined = undefined;
  private session: audio.AudioSessionManager | undefined = undefined;
  // a talk's microphone being opened: a stop meanwhile closes it once open
  private opening: number = 0;

  /** The bar's microphone (or a swipe's): a talk begins, or the one on ends. */
  tap(): void {
    if (this.voice?.talking()) {
      this.voice.press('mic');
      return;
    }
    this.begin();
  }

  /** The layer over the keys tapped. */
  mask(): void {
    this.voice?.press('mask');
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

  /** The field gone: what shows is typed while it still can be. */
  inputEnded(): void {
    if (this.voice?.talking()) {
      this.voice.press('inputEnded');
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
      this.voice = new Voice(bytes, () => this.turns());
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'voice: %{public}s', (e as Error).message);
    }
    return this.voice;
  }

  private begin(): void {
    if (Typing.inPassword()) {
      return;
    }
    const root = Typing.voiceRoot();
    if (root === undefined) {
      Typing.tell(NO_PACK);
      return;
    }
    if (voicePack(root) === null) {
      if (!this.importOwn(root)) {
        Typing.tell(NO_PACK);
      }
      return;
    }
    const clip = BuildProfile.DEBUG && BuildProfile.UAT ? this.uatClip(root) : '';
    const clipped = clip.length > 0;
    if (!clipped && basicMode()) {
      Typing.tell(BASIC_MODE);
      return;
    }
    if (!clipped && !granted()) {
      Typing.tell(NO_PERMISSION, () => Typing.openApp(SETTINGS_PAGE, { 'scroll': 'voice' }), '去允许');
      return;
    }
    const voice = this.made();
    if (voice === undefined) {
      Typing.tell(NO_MICROPHONE);
      return;
    }
    try {
      if (!voice.begin(Typing.voiceEngine(), root, Typing.voiceField(), true)) {
        Typing.tell(NO_PACK);
        return;
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'voice begin: %{public}s', (e as Error).message);
      return;
    }
    VOICE_SHOWN.heard = '';
    VOICE_SHOWN.level = 0;
    VOICE_SHOWN.status = '准备中…';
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
        this.begin();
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
        if (first) {
          // how long the microphone takes to hear, on a phone
          first = false;
          hilog.info(DOMAIN, TAG, 'voice microphone: first read in %{public}d ms', Date.now() - opened);
        }
        voice.pcm(buffer);
      });
      // a call, an alarm: what comes next is not speech
      capturer.on('audioInterrupt', (e: audio.InterruptEvent) => {
        if (e.hintType === audio.InterruptHint.INTERRUPT_HINT_PAUSE || e.hintType === audio.InterruptHint.INTERRUPT_HINT_STOP) {
          voice.press('interrupted');
        }
      });
      this.pausePlayback();
      await capturer.start();
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'voice microphone: %{public}s', JSON.stringify(e));
      this.closeMicrophone();
      voice.noMicrophone();
    }
  }

  // Android's 说话时暂停播放: other apps' playback paused while the talk listens
  private pausePlayback(): void {
    try {
      this.session = audio.getAudioManager().getSessionManager();
      this.session.activateAudioSession({ concurrencyMode: audio.AudioConcurrencyMode.CONCURRENCY_PAUSE_OTHERS })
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
    session?.deactivateAudioSession().catch(() => {});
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

  private apply(t: VoiceTurn): void {
    if (t.kind === 'status') {
      VOICE_SHOWN.status = t.text;
    } else if (t.kind === 'show') {
      VOICE_SHOWN.heard = t.text;
    } else if (t.kind === 'level') {
      VOICE_SHOWN.level = t.level;
    } else if (t.kind === 'compose') {
      Typing.voiceCompose(t.text, t.composing);
    } else if (t.kind === 'commit') {
      hilog.info(DOMAIN, TAG, 'voice committed %{public}d characters', t.text.length);
      Typing.voiceCommit(t.text);
    } else if (t.kind === 'stopMic') {
      this.closeMicrophone();
    } else if (t.kind === 'end') {
      this.closeMicrophone();
      VOICE_SHOWN.on = false;
      if (t.text.length > 0) {
        Typing.tell(t.text);
      }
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

// the app's grant: the keyboard cannot ask for it itself
function granted(): boolean {
  try {
    const info = bundleManager.getBundleInfoForSelfSync(bundleManager.BundleFlag.GET_BUNDLE_INFO_WITH_APPLICATION);
    return abilityAccessCtrl.createAtManager().checkAccessTokenSync(info.appInfo.accessTokenId, MICROPHONE) ===
      abilityAccessCtrl.GrantStatus.PERMISSION_GRANTED;
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'microphone grant: %{public}s', JSON.stringify(e));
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
        .fontColor(this.color('keyText'))
        .id('voice-status')
      Text(HINT)
        .fontSize(13)
        .fontColor(this.color('altKeyText'))
    }
    .width('100%')
    .height('100%')
    .padding(16)
    .backgroundColor(this.color('keyboard'))
    .onClick(() => VOICE.mask())
    .id('voice-layer')
  }
}
