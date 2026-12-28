// Voice input, tapped (Android's VoiceTapOverlay) or the space held (VoiceHoldOverlay): the microphone opened here, its
// samples to the Rust talk (libyoumo_ohos.so's Voice), and what the talk says to do done on the field, the layer over
// the keys and the notice bar.
import { audio } from '@kit.AudioKit';
import { fileIo as fs, statfs } from '@kit.CoreFileKit';
import { inputMethodEngine } from '@kit.IMEKit';
import { resourceManager } from '@kit.LocalizationKit';
import { CALIBRATION, calibrationDevice } from '../common/VoiceCalibration';
import { hilog } from '@kit.PerformanceAnalysisKit';
import BuildProfile from 'BuildProfile';
import {
  Voice, voiceCpu, voiceFieldLeft, voiceImport, VoiceImported, voicePackState, voiceSpeedStop, voiceStamp, voiceSweep, VoiceTalk,
  VoiceTurn
} from 'libyoumo_ohos.so';
import { HOME_PAGE } from '../common/InputMethods';
import { micGranted } from '../common/Microphone';
import { HeldShown, VoiceHeld } from '../common/VoiceHeld';
import { VoiceLost } from './VoiceLost';
import { heatNow, powerModeNow, VoiceHeat } from './VoiceHeat';
import { VoiceQuiet, VoiceStopped } from './VoiceStopped';
import { VoiceWait } from './VoiceWait';
import { phoneLine, TalkEnd, VOICE_LAST, voiceLastLine } from '../common/VoiceLast';
import { SpeedDesk } from '../common/VoiceSpeed';
import { speedHere, tellSpeed } from '../common/VoiceSpeedCalls';
import { CANDIDATES, CandidateState } from './CandidateBar';
import { css } from './scene/ScenePainter';
import { VoiceHooks } from './FieldVoice';
import { Typing } from './Typing';
import { KeyFeedback } from './KeyFeedback';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const SILERO = 'voice/silero_vad.ort';
// the tests' recording in place of the microphone (UatReset's voice-clip), in a UAT build alone
const UAT_CLIP = 'uat-voice.wav';
const OWN_PACK = 'voice/pack.youmopack';
const OWN_CLIP = 'voice/clip.wav';
const IMPORTING = '正在导入资源包…';
const NO_PACK = '导入语音包后才能使用语音输入';
const UNREADABLE = '语音写法读取失败：这次说话没用上你定的写法，文件原样留着';
const NO_PERMISSION = '先在幽默输入法 App 里允许麦克风';
const BASIC_MODE = '基础模式下系统不让输入法录音，要用语音请在系统设置里把幽默输入法切到完整模式';
// the voice's own side did not start (silero, the native library): not the microphone's fault
const NO_ENGINE = '语音模型载入失败';
// as voice.rs says them of a talk that ends by itself
const CUT_SHORT = '最后几个字可能没识别完';
const FAILED = '语音识别出错';
const HINT = '等字出齐，再点这里或麦克风结束';
const HOLD_HINT = '松开 上屏 · 上滑 取消';
const HOLD_CANCEL = '松开手指，取消输入';
// past the frame that takes the layer away: the power service and the data group may be slow to answer
const LAST_AFTER_MS = 100;
// VoiceHoldOverlay's CANCEL_SHARE: sliding up this much of the keys' height drops what was said
export const CANCEL_SHARE = 0.25;

/** The layer over the keys while a talk is on. */
@ObservedV2
export class VoiceShown implements HeldShown {
  @Trace on: boolean = false;
  @Trace status: string = '';
  @Trace heard: string = '';
  @Trace level: number = 0;
  // the space held; slid up into the cancel zone
  @Trace hold: boolean = false;
  @Trace cancelling: boolean = false;
}

export const VOICE_SHOWN: VoiceShown = new VoiceShown();

/** 悬浮语音键盘's side of the talk its key began: told what the talk does by itself. */
export interface BoardTalk {
  /** A stretch of it is about to go into the field. */
  lands(): void;
  /** It went. */
  wrote(text: string): void;
  interrupted(): void;
  /** It listens no more. */
  stopped(): void;
  /** The field or the keyboard goes: whether nothing said is to be typed (the finger where a lift cancels). */
  drops(): boolean;
  /** All of it done, [said] on the notice bar. */
  over(said: string): void;
}

/** What the board asks of the voice; VOICE, or a test's. */
export interface BoardVoice {
  ready: boolean;
  /** Told why not where it is not to be opened. */
  boardOpens(): boolean;
  beginPressed(board: BoardTalk): boolean;
  /** One of voice_board::Act's, a talk's. */
  boardDoes(act: number): void;
}

class VoiceInput implements BoardVoice {
  private board: BoardTalk | undefined = undefined;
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
  ready: boolean = false;
  // 语音写法's generation whose failure to read was told
  private unreadTold: number = -1;
  private held: VoiceHeld = new VoiceHeld();
  // the talk's times for the last talk's numbers (VoiceLast): its start, 0 with none on; what ended it and when, 0 not
  // yet; and the last text typed after that, 0 for none
  private beganAt: number = 0;
  private stoppedAt: number = 0;
  private endedBy: TalkEnd = '停下';
  private typedAt: number = 0;
  private lost: VoiceLost = new VoiceLost();
  private wait: VoiceWait = new VoiceWait();
  private stopped: VoiceStopped = new VoiceStopped();
  private quiet: VoiceQuiet = new VoiceQuiet();
  private readonly heat: VoiceHeat = new VoiceHeat();
  private desk: SpeedDesk = new SpeedDesk();

  /** 悬浮语音键盘 may be opened: a pack to talk with, and the system lets it record; else why not is said. */
  boardOpens(): boolean {
    const root = Typing.voiceRoot();
    if (root === undefined) {
      Typing.tell(NO_PACK);
      return false;
    }
    if (!this.packReady(root, false)) {
      return false;
    }
    if (basicMode()) {
      Typing.tell(BASIC_MODE);
      return false;
    }
    this.ready = true;
    return true;
  }

  /** Its key pressed: held or tapped is not known yet. */
  beginPressed(board: BoardTalk): boolean {
    if (this.talking()) {
      return false;
    }
    this.begin(0, board);
    return this.talking();
  }

  /** voice_board::Act's numbers. */
  boardDoes(act: number): void {
    const voice = this.voice;
    if (voice === undefined || !voice.talking()) {
      return;
    }
    if (act === 2) {
      voice.goesOn();
      this.quiet.began(() => this.wentQuiet());
    } else if (act === 3 || act === 4) {
      KeyFeedback.buzz(this.held.zone(VOICE_SHOWN, act === 3));
    } else if (act === 8) {
      voice.press('again');
    } else if (act === 9) {
      this.stopping('取消');
      this.dropped(voice);
    } else {
      this.stopping(act === 5 ? '松手' : act === 6 ? '点停' : '停下');
      voice.press(act === 5 ? 'lift' : act === 6 ? 'mic' : 'interrupted');
      this.held.lift(VOICE_SHOWN);
    }
  }

  private dropped(voice: Voice): void {
    voice.cancel();
    this.wait.over();
    this.ended('');
  }

  /** The bar's microphone (or a swipe's): a talk begins, or the one on ends. While the space is held, nothing. */
  tap(): void {
    if (this.voice?.talking()) {
      this.tapped('点停');
      this.voice.press('mic');
      return;
    }
    this.begin(0);
  }

  /** The layer over the keys tapped; once a held space is let go, a press that cuts the tail short. */
  mask(): void {
    this.tapped('点停');
    this.voice?.press(this.voice.holding() ? 'again' : 'mask');
  }

  // a tap that ends a tapped talk: a held one is the finger's on the space
  private tapped(by: TalkEnd): void {
    if (!this.holding()) {
      this.stopping(by);
    }
  }

  private wentQuiet(): void {
    this.stopping('停下');
    this.voice?.press('quiet');
    this.board?.stopped();
  }

  // the talk on stops listening: from here what follows is counted
  private stopping(by: TalkEnd): void {
    this.quiet.over();
    if (this.beganAt > 0 && this.stoppedAt === 0) {
      this.stoppedAt = Date.now();
      this.endedBy = by;
      this.stopped.began(() => this.closeMicrophone(), () => this.voice?.beats() ?? 0, () => this.giveUp());
    }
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

  /** SpaceLongPressBehavior.talks: a held space may be a talk only with a pack to talk with, outside a password. */
  talks(): boolean {
    return this.ready && !Typing.inPassword();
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
      KeyFeedback.buzz(this.held.zone(VOICE_SHOWN, zone === 1));
      VOICE_SHOWN.status = zone === 1 ? HOLD_CANCEL : HOLD_HINT;
    }
  }

  /** The held space let go; [cancelled]: the system took the touch, and nothing is typed. */
  lift(cancelled: boolean): void {
    this.voice?.press(cancelled ? 'dropped' : 'lift');
    if (!(this.voice?.talking() ?? false)) {
      this.stopping('取消');
      this.wait.over();
      this.ended('');
      return;
    }
    if (!cancelled) {
      this.stopping('松手');
      this.held.lift(VOICE_SHOWN);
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
    this.lost.takenOff();
    this.voice?.taken(gone ? 'gone' : 'away');
  }

  /** The field started again ([started]), or changed, during a talk: [same] the one it began in, [owns] its preview
   *  still the talk's. */
  fieldChanged(same: boolean, owns: boolean, started: boolean): void {
    if (this.voice?.talking()) {
      this.voice.field(same, Typing.inPassword(), owns);
      const now = this.wait.told(same, started, () => {
        this.staysIn();
        this.leave(true);
      });
      if (now === 'back') {
        this.lost.untyped('', (text: string, shown: string) => Typing.voice.rest(text, shown));
      } else if (now === 'left') {
        // another field of the same window starts with no inputStop of the last
        this.leave(false);
      }
    }
  }

  // no other field started: the preview comes off this very one, and all of it is to be offered
  private staysIn(): void {
    Typing.voice.commit('');
    this.lost.stays(Typing.privateField());
  }

  talking(): boolean {
    return this.voice?.talking() ?? false;
  }

  /** Another of the bar's buttons, the candidates: they act as usual and the talk types what it has. */
  outside(): void {
    if (this.voice?.talking()) {
      this.tapped('停下');
      this.voice.press('outside');
    }
  }

  /** The keyboard hidden, the field kept. */
  hidden(): void {
    const root = Typing.voiceRoot();
    if (root !== undefined && this.desk.hidden()) {
      voiceSpeedStop();
      tellSpeed(root, this.desk.answer());
    }
    if (this.voice?.talking()) {
      this.stopping('停下');
      if (this.board?.drops() ?? false) {
        this.dropped(this.voice);
        return;
      }
      this.voice.press('hidden');
    }
  }

  /** The field is told to have ended. */
  inputEnded(): void {
    if (this.wait.over()) {
      this.staysIn();
    }
    this.leave(false);
  }

  // the talk's field about to go: what shows typed into it before it is let go, as Android's `leave()`; the run's commit
  // waited for a while, else the preview as it stands. [stays]: it is the talk alone that goes, the field on under it
  private leave(stays: boolean): void {
    const voice = this.voice;
    if (voice === undefined || !voice.talking()) {
      return;
    }
    this.stopping('停下');
    // no tail is heard: not after what the talk's thread is still at
    this.closeMicrophone();
    let dropped = false;
    this.lost.leave(stays);
    if (this.board?.drops() ?? false) {
      voice.cancel();
      dropped = true;
      this.lost.dropped();
    }
    for (const t of dropped ? [] : voice.leave(Typing.voiceEngine(), Typing.voice.askNow())) {
      if (t.kind === 'dropped') {
        dropped = true;
        this.lost.dropped();
      } else {
        this.apply(t);
      }
    }
    Typing.voice.leave(!dropped);
    if (this.lost.refusedLeaving()) {
      this.lose(voiceFieldLeft(this.lost.typed));
    }
    if (!voice.talking()) {
      this.ended('');
    }
    this.lost.leaving = false;
  }

  // what shows is typed without the talk, which would never answer; the field stays, and the board's keys waiting for the
  // text with it
  private giveUp(): void {
    // what it answered before it hung
    this.turns();
    if (!this.talking()) {
      return;
    }
    hilog.warn(DOMAIN, TAG, 'voice: the talk hung, ended without it');
    this.voice?.cancel();
    const shows = Typing.voice.shows();
    if (shows.length > 0) {
      this.apply({ kind: 'commit', text: shows, composing: '', level: 0 });
    }
    // with no preview, what only the layer showed is offered
    this.lost.leave(true);
    this.ended(this.lost.typed ? CUT_SHORT : FAILED);
  }

  /** The system is short of memory: the models kept for the next talk go now. */
  memoryLow(): void {
    this.voice?.letGo();
  }

  /** The voice settings page asks for 测速 numbered [run], again and again while it waits; '' for none. */
  speed(run: string): void {
    const root = Typing.voiceRoot();
    const resources = Typing.resourcesOf();
    if (root === undefined || resources === undefined) {
      return;
    }
    const act = this.desk.asked(run, Date.now(), this.talking());
    if (act.stop) {
      voiceSpeedStop();
      this.voice?.letGo();
    }
    if (act.busy.length > 0) {
      tellSpeed(root, { run: run, done: [], failed: '', busy: act.busy });
    }
    if (act.measure) {
      this.measure(resources, root);
    }
  }

  private async measure(resources: resourceManager.ResourceManager, root: string): Promise<void> {
    tellSpeed(root, this.desk.answer());
    let failed = '';
    try {
      await speedHere(resources, root, () => this.desk.goesOn(Date.now()), (done) => {
        this.desk.measured(done);
        tellSpeed(root, this.desk.answer());
      });
    } catch (e) {
      failed = (e as Error).message;
    }
    this.desk.over(failed);
    tellSpeed(root, this.desk.answer());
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
      // 0.8.0 kept it in the keyboard's own files, which the app does not see
      const before = `${Typing.filesOf()}/${CALIBRATION}`;
      const root = Typing.voiceRoot();
      this.voice = new Voice(bytes, () => this.turns(), root === undefined ? before : `${root}/${CALIBRATION}`, calibrationDevice(), before);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'voice: %{public}s', (e as Error).message);
    }
    return this.voice;
  }

  // true with a pack that runs, else why not told; [talks]: a debug HAP's own pack begins a talk once in
  private packReady(root: string, talks: boolean): boolean {
    const pack = voicePackState(root);
    if (pack.state === 'ready') {
      return true;
    }
    if (pack.state !== 'missing' || !this.importOwn(root, talks)) {
      // an update of the app is not to be had there
      if (pack.state === 'needsNewerApp') {
        Typing.tell(pack.tip);
      } else {
        Typing.tell(pack.tip, () => Typing.openApp(HOME_PAGE), '去导入');
      }
    }
    return false;
  }

  // [hold]: the held space's cancel distance in px, 0 for a tap; [board]: 悬浮语音键盘's, its key pressed
  private begin(hold: number, board?: BoardTalk): void {
    if (Typing.inPassword()) {
      return;
    }
    const root = Typing.voiceRoot();
    if (root === undefined) {
      Typing.tell(NO_PACK);
      return;
    }
    if (!this.packReady(root, true)) {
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
      hold: hold,
      pressed: board !== undefined
    };
    try {
      // a preview would take the place of what is selected, gone though the talk is cancelled: the layer alone shows it
      if (!voice.begin(Typing.voiceEngine(), root, Typing.voiceField(), !Typing.selecting() && !Typing.inTerminal(), talk)) {
        Typing.tell(NO_PACK);
        return;
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'voice begin: %{public}s', (e as Error).message);
      Typing.tell(NO_ENGINE);
      return;
    }
    this.began(voice, hold, board);
    const note = voice.note();
    if (!settings.voiceWritingOk && settings.voiceWritingGen !== this.unreadTold) {
      this.unreadTold = settings.voiceWritingGen;
      Typing.tell(UNREADABLE);
    } else if (note.length > 0) {
      Typing.tell(note);
    }
    if (clipped) {
      hilog.info(DOMAIN, TAG, 'voice: the UAT recording in place of the microphone');
      voice.clip(clip);
    } else {
      this.listen(voice);
    }
    // the talk's begin stopped the measuring itself
    if (this.desk.talk()) {
      tellSpeed(root, this.desk.answer());
    }
  }

  /** [voice]'s talk is on, the microphone not open yet: the harness's begins here. */
  began(voice: Voice, hold: number, board?: BoardTalk): void {
    this.voice = voice;
    this.board = board;
    this.stopped.over();
    this.quiet.over();
    // a finger's is the finger's to end; the board's is one till it goes on without
    if (hold === 0 && board === undefined) {
      this.quiet.began(() => this.wentQuiet());
    }
    this.heat.watch((level: number, mode: number) => voice.heat(level, mode));
    // in first: the preview's own cursor ends what is typed
    if (Typing.composing()) {
      Typing.commitFirst();
    }
    const hooks: VoiceHooks = {
      field: '',
      restarted: (same: boolean, owns: boolean, started: boolean) => this.fieldChanged(same, owns, started),
      taken: (gone: boolean) => this.taken(gone),
      asideWaits: () => this.lost.waits
    };
    Typing.voice.began(hooks);
    this.held.began(hold > 0);
    this.beganAt = Date.now();
    this.stoppedAt = 0;
    this.typedAt = 0;
    this.lost.began(Typing.privateField());
    VOICE_SHOWN.heard = '';
    VOICE_SHOWN.level = 0;
    VOICE_SHOWN.hold = hold > 0;
    VOICE_SHOWN.cancelling = false;
    VOICE_SHOWN.status = hold > 0 ? HOLD_HINT : '准备中…';
    VOICE_SHOWN.on = true;
  }

  // a debug HAP's voice pack (build-hap.sh's VOICE_PACK), for an install without the data group: unpacked into the
  // keyboard's own files, then the talk begins
  private importOwn(root: string, talks: boolean): boolean {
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
        if (talks) {
          this.begin(0);
        }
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
          this.interrupted();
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

  /** The system took the microphone during a talk; the harness's is taken here. */
  interrupted(): void {
    if (this.board !== undefined) {
      this.board.interrupted();
    } else {
      this.stopping('停下');
      this.voice?.press('interrupted');
    }
    this.closeMicrophone();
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

  /** The talk has something to say. */
  turns(): void {
    const voice = this.voice;
    if (voice === undefined) {
      return;
    }
    for (const t of voice.turn(Typing.voiceEngine(), Typing.voice.askNow())) {
      this.apply(t);
    }
  }

  // the layer gone and the microphone closed, [said] on the notice bar; of what a hidden keyboard cannot say only the
  // field left is kept for the next
  private ended(said: string): void {
    this.quiet.over();
    this.heat.close();
    this.closeMicrophone();
    if (this.wait.over()) {
      this.staysIn();
      this.lost.leave(true);
    }
    VOICE_SHOWN.on = false;
    VOICE_SHOWN.hold = false;
    // a dropped talk ends with no turn of its own for the preview, which would stay and be typed with the next one
    Typing.voice.commit('');
    Typing.voice.ended();
    if (this.lost.ended(VOICE_SHOWN.heard) || said === voiceFieldLeft(false)) {
      this.lose(voiceFieldLeft(this.lost.typed));
    } else if (said.length > 0 && !this.lost.leaving && Typing.shown.showing) {
      Typing.tell(said);
    }
    this.tellLast();
    // after: a talk that failed by itself is counted as stopped there, which would close the next one's microphone
    this.stopped.over();
    const board = this.board;
    this.board = undefined;
    board?.over(said);
  }

  // the field took none of it: what was said offered to the next, [said] where there is nothing to offer
  private lose(said: string): void {
    const pieces = this.lost.offered();
    if (pieces.length === 0) {
      Typing.tellAtNext(said);
    } else {
      Typing.offerPieces(pieces);
    }
    if (!this.lost.leaving && Typing.shown.showing) {
      Typing.sayNext();
    }
  }

  // the talk ended: its numbers to the log and, for the voice settings page, the data group
  private tellLast(): void {
    if (this.beganAt === 0) {
      return;
    }
    this.stopping('停下');
    const spoke = this.stoppedAt - this.beganAt;
    // all of it in before the stop, as a tapped talk's settles while it is said: at once
    const toText = this.typedAt > 0 ? this.typedAt - this.stoppedAt : this.lost.typed ? 0 : -1;
    hilog.info(DOMAIN, TAG, 'voice: spoke %{public}d ms, the stop to the text %{public}d ms', spoke, toText);
    const lines = [voiceLastLine(new Date(), spoke, toText, this.endedBy, voiceCpu()), this.voice?.talked(toText) ?? ''];
    this.beganAt = 0;
    const root = Typing.voiceRoot();
    if (root !== undefined) {
      setTimeout(() => writeLast(root, lines), LAST_AFTER_MS);
    }
  }

  // [text] of the talk's to type, and whether the field took it
  private took(text: string, taken: boolean): void {
    if (this.lost.took(text, taken, (text: string, shown: string) => Typing.voice.rest(text, shown), Typing.voiceAside())) {
      this.typedAt = this.stoppedAt > 0 ? Date.now() : 0;
      this.board?.wrote(text);
    }
  }

  private apply(t: VoiceTurn): void {
    if (t.kind === 'status') {
      if (this.held.status(VOICE_SHOWN, t.text)) {
        KeyFeedback.buzz(true);
      }
    } else if (t.kind === 'show') {
      this.quiet.heard();
      VOICE_SHOWN.heard = t.text;
    } else if (t.kind === 'level') {
      this.held.level(VOICE_SHOWN, t.level);
    } else if (t.kind === 'compose') {
      if (t.text.length > 0) {
        this.board?.lands();
      }
      this.took(t.text, Typing.voice.compose(t.text, t.composing));
      this.lost.composes(Typing.voice.shows());
    } else if (t.kind === 'commit') {
      hilog.info(DOMAIN, TAG, 'voice committed %{public}d characters', t.text.length);
      this.board?.lands();
      this.took(t.text, Typing.voice.commit(t.text));
    } else if (t.kind === 'untyped') {
      this.lost.untyped(t.text, (text: string, shown: string) => Typing.voice.rest(text, shown));
    } else if (t.kind === 'stopMic') {
      // the talk's own stop: a call, a recognizing that cannot keep up
      this.stopping('停下');
      this.closeMicrophone();
      this.board?.stopped();
    } else if (t.kind === 'end') {
      this.ended(t.text);
    }
  }
}

function writeLast(root: string, lines: string[]): void {
  try {
    const f = fs.openSync(`${root}/${VOICE_LAST}`, fs.OpenMode.CREATE | fs.OpenMode.WRITE_ONLY | fs.OpenMode.TRUNC);
    try {
      fs.writeSync(f.fd, lines.concat([phoneNow()]).filter((l: string) => l.length > 0).join('\n'));
    } finally {
      fs.closeSync(f);
    }
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'voice last: %{public}s', (e as Error).message);
  }
}

function phoneNow(): string {
  return phoneLine(powerModeNow(), heatNow());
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
  @Local bar: CandidateState = CANDIDATES;
  private scroller: Scroller = new Scroller();

  private color(name: string): string {
    const argb = this.colors[name] ?? 0xFF808080;
    return `#${(argb >>> 0).toString(16).padStart(8, '0')}`;
  }

  build() {
    Column({ space: 12 }) {
      // a long talk's newest words show: an ellipsis at the start is one line's only
      Scroll(this.scroller) {
        Text(this.shown.heard)
          .fontSize(20)
          .fontColor(this.color('keyText'))
          .width('100%')
          .onSizeChange(() => this.scroller.scrollEdge(Edge.Bottom))
      }
      .scrollBar(BarState.Off)
      .enableScrollInteraction(false)
      .width('100%')
      .layoutWeight(1)
        .id('voice-heard')
      Row({ space: 4 }) {
        ForEach([0.5, 0.8, 1, 0.8, 0.5], (k: number, i: number) => {
          Column()
            .width(6)
            .height(8 + 40 * k * Math.min(1, this.shown.level))
            .borderRadius(3)
            .backgroundColor(this.bar.shell?.wave === undefined ? this.color('accentKey') : css(this.bar.shell.wave))
        }, (k: number, i: number) => `${i}`)
      }
      .height(48)
      .padding({ left: 24, right: 24 })
      .borderRadius(24)
      .backgroundColor(css(this.bar.shell?.waveFill ?? 0))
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
    // the keys behind a see-through ground are blurred, 16 px where the theme does not say (Android's VoiceGlass)
    .backdropBlur(this.bar.shell?.voiceFill === undefined ? 0 :
      this.bar.shell.voiceBlurDp === undefined ? 16 : this.getUIContext().vp2px(this.bar.shell.voiceBlurDp))
    .backgroundColor(this.bar.shell?.voiceFill === undefined ? this.color('keyboard') : css(this.bar.shell.voiceFill))
    .onClick(() => VOICE.mask())
    .id('voice-layer')
  }
}
