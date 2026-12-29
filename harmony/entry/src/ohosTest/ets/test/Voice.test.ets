import { hilog } from '@kit.PerformanceAnalysisKit';
import { fileIo } from '@kit.CoreFileKit';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { afterEach, describe, it, expect, TestType } from '@ohos/hypium';
import { voiceLibraries } from 'libyoumo_voice.so';
import {
  Voice, voiceCpu, voiceDelete, VoiceImport, voiceImport, voicePack, voicePackState, voiceReplacing, VoiceField,
  voiceSpeed, voiceSpeedStop, voiceStamp, voiceStartLine,
  VoiceTalk, VoiceTurn, voiceWritingEdited, voiceWritingFormat, voiceWritingImported, voiceWritingRead, VoiceAskNow
} from 'libyoumo_ohos.so';
import { need } from '../harness/Strict';
import { HeldShown, VoiceHeld } from '../../../main/ets/common/VoiceHeld';

const NOWHERE: VoiceAskNow = { on: false, sensitive: false, started: false };
const FIELD: VoiceField = {
  search: false, uri: false, email: false, sends: false, shortMessage: false, multiLine: true, package: ''
};

const TALK: VoiceTalk = { endMark: 'Auto', sensitivity: 'Normal', marksAsSpaces: false, unitSymbols: false, writing: '', habits: true, hold: 0 };

function context() {
  return abilityDelegatorRegistry.getAbilityDelegator().getAppContext();
}

function silero(): ArrayBuffer {
  const bytes = context().resourceManager.getRawFileContentSync('voice/silero_vad.ort');
  return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
}

function speedClip(): ArrayBuffer {
  const bytes = context().resourceManager.getRawFileContentSync('voice/speed.wav');
  return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
}

let made: string = '';

// not in the cache: the system empties it at any time, half a pack too
function emptyDir(name: string): string {
  made = `${context().filesDir}/${name}`;
  deleteDir();
  fileIo.mkdirSync(made);
  return made;
}

function deleteDir(): void {
  if (made.length > 0 && fileIo.accessSync(made)) {
    fileIo.rmdirSync(made);
  }
}

// the clip's samples, fed [BLOCK] bytes a tenth of a second at a time as the microphone reads them
const BLOCK = 3200;

function pcmOf(path: string): ArrayBuffer {
  const f = fileIo.openSync(path, fileIo.OpenMode.READ_ONLY);
  try {
    const all = new ArrayBuffer(fileIo.statSync(path).size);
    fileIo.readSync(f.fd, all);
    // a plain 44-byte header, as tools/replay.sh's clip has
    return all.slice(44);
  } finally {
    fileIo.closeSync(f);
  }
}

// the voice library loads in the app's process, its C and C++ libraries linked as built (tools/build-voice.sh)
export default function voiceTest() {
  describe('Voice', () => {
    afterEach(() => deleteDir());

    it('loads_with_its_libraries', TestType.FUNCTION, () => {
      const said = voiceLibraries();
      hilog.info(0x5970, 'youmo', 'voice: %{public}s', said);
      expect(said.startsWith('sherpa-onnx 2.0.4, onnxruntime 1.32.0, ggml CPU: ')).assertTrue();
    });

    it('no_pack_no_talk_and_a_file_not_a_pack_is_refused', TestType.FUNCTION, async () => {
      const root = emptyDir('voice-none');
      expect(voicePack(root)).assertNull();
      const voice = new Voice(silero(), () => {});
      expect(voice.begin(null, root, FIELD, true, TALK)).assertFalse();
      expect(voice.talking()).assertFalse();
      const junk = `${root}/junk.youmopack`;
      const w = fileIo.openSync(junk, fileIo.OpenMode.CREATE | fileIo.OpenMode.WRITE_ONLY);
      fileIo.writeSync(w.fd, 'not a zip at all');
      fileIo.closeSync(w);
      const r = fileIo.openSync(junk, fileIo.OpenMode.READ_ONLY);
      try {
        const done = await voiceImport(r.fd, 0, -1, root, 1 << 30);
        expect(done.version).assertEqual(0);
        expect(done.said).assertEqual('不是幽默输入法的资源包');
      } finally {
        fileIo.closeSync(r);
      }
      expect(voicePack(root)).assertNull();
      const none = voicePackState(root);
      expect(none.state).assertEqual('missing');
      expect(none.tip.length > 0).assertTrue();
    });

    it('the_writing_page_reads_edits_and_writes_its_file', TestType.FUNCTION, () => {
      const page = voiceWritingRead('微信\tWeChat\n？？？\n');
      expect(page.rules.length).assertEqual(1);
      expect(page.skipped).assertEqual(1);
      const added = voiceWritingEdited(page.rules, null, '公斤', 'kg', true);
      expect(added.problem).assertEqual('');
      expect(added.rules?.length ?? 0).assertEqual(2);
      const twice = voiceWritingEdited(added.rules ?? [], null, '微信', 'Weixin', false);
      expect(twice.field).assertEqual('said');
      const file = voiceWritingFormat(added.rules ?? [], page.unread);
      expect(file).assertContain('微信\tWeChat');
      expect(file).assertContain('？？？');
      const imported = voiceWritingImported([], file);
      expect(imported.rules.length).assertEqual(2);
      expect(voiceStartLine(true, '')).assertEqual('按住空格说话，或点工具栏的麦克风');
      expect(voiceStartLine(false, '')).assertContain('长按空格没设成说话');
    });

    // the real models on a recording, where tools put both in the app's files (voice.youmopack, clip.wav): the voice
    // pack unpacked, the four models loaded through libyoumo_voice.so, and the recording's text typed
    it('a_recording_through_the_pack_is_typed', TestType.FUNCTION, async () => {
      const files = context().getApplicationContext().filesDir + '/voice';
      // a strict run fails without them; any other says so in the log, as hypium passes a case that returns
      if (!need(fileIo.accessSync(`${files}/voice.youmopack`) && fileIo.accessSync(`${files}/clip.wav`),
        'voice.youmopack and clip.wav in files: the real models not run')) {
        return;
      }
      const root = emptyDir('voice-real');
      const stamp = voiceStamp(root);
      const pack = fileIo.openSync(`${files}/voice.youmopack`, fileIo.OpenMode.READ_ONLY);
      try {
        // the App's import, cancelled at once, leaves nothing; run again it imports, and once more it is already there
        const cancelled = new VoiceImport();
        const first = cancelled.run(pack.fd, 0, -1, root, 8 * 2 ** 30);
        cancelled.cancel();
        const c = await first;
        expect(c.outcome === 'cancelled' || c.outcome === 'imported').assertTrue();
        if (c.outcome === 'cancelled') {
          expect(voicePackState(root).state).assertEqual('missing');
        }
        const run = new VoiceImport();
        const done = await run.run(pack.fd, 0, -1, root, 8 * 2 ** 30);
        expect(done.outcome === 'imported' || done.outcome === 'already').assertTrue();
        expect(done.engine).assertEqual('base');
        expect(voiceReplacing(pack.fd, 0, root)).assertEqual('');
        const again = await new VoiceImport().run(pack.fd, 0, -1, root, 8 * 2 ** 30);
        expect(again.outcome).assertEqual('already');
      } finally {
        fileIo.closeSync(pack);
      }
      expect(voiceStamp(root) === stamp).assertFalse();
      const ready = voicePackState(root);
      expect(ready.state).assertEqual('ready');
      expect(ready.tip).assertEqual('');
      expect(voicePack(root)?.engine ?? '').assertEqual('base');
      const turns: VoiceTurn[] = [];
      let voice: Voice | undefined = undefined;
      const ended = new Promise<void>((done: () => void) => {
        voice = new Voice(silero(), () => {
          for (const t of voice!.turn(null, NOWHERE)) {
            turns.push(t);
            if (t.kind === 'end') {
              done();
            }
          }
        });
      });
      const v = voice as Voice | undefined;
      // 测速 stopped by its page, then by the user's talk, which still types all of the recording
      let refused: string[] = [];
      for (const stop of [() => voiceSpeedStop(), () => {
        expect(v?.begin(null, root, FIELD, false, TALK) ?? false).assertTrue();
      }]) {
        const measured = voiceSpeed(root, speedClip(), 1, false).then(() => '').catch((e: Error) => e.message);
        stop();
        refused = refused.concat([await measured]);
      }
      expect(refused.join()).assertEqual('测速停了,测速停了');
      v?.clip(`${files}/clip.wav`);
      await ended;
      const typed = turns.filter((t: VoiceTurn) => t.kind === 'commit').map((t: VoiceTurn) => t.text).join('');
      hilog.info(0x5970, 'youmo', 'voice test typed: %{public}s', typed);
      expect(typed.length > 0).assertTrue();
      expect(turns.some((t: VoiceTurn) => t.kind === 'status' && t.text === '正在听…')).assertTrue();
      // the talk's models are kept: let go for it, with no letGo
      const speed = await voiceSpeed(root, speedClip(), 1, false);
      expect(speed.decode).assertLarger(0);
      v?.letGo();
      voiceDelete(root);
      expect(voicePackState(root).state).assertEqual('missing');
    });
    // the space held over a recording with the enhanced pack (fun.youmopack, as the phone that waited had), read on as
    // the microphone is till the talk stops it, then let go: the layer says 识别中… at once though the talk is still held,
    // and the text comes soon after, not a wait the layer sits through
    it('a_held_talk_types_soon_after_the_lift', TestType.FUNCTION, async () => {
      const files = context().getApplicationContext().filesDir + '/voice';
      const packFile = `${files}/fun.youmopack`;
      if (!need(fileIo.accessSync(packFile) && fileIo.accessSync(`${files}/clip.wav`),
        'fun.youmopack and clip.wav in files: the held talk on the enhanced models not run')) {
        return;
      }
      const root = emptyDir('voice-held');
      const pack = fileIo.openSync(packFile, fileIo.OpenMode.READ_ONLY);
      try {
        const done = await new VoiceImport().run(pack.fd, 0, -1, root, 8 * 2 ** 30);
        expect(done.outcome).assertEqual('imported');
        expect(done.engine).assertEqual('fun');
      } finally {
        fileIo.closeSync(pack);
      }
      const pcm = pcmOf(`${files}/clip.wav`);
      let onTurns: () => void = () => {};
      const v = new Voice(silero(), () => onTurns());
      // the models' first load, then kept for the next talk
      for (let talk = 0; talk < 2; talk++) {
        const turns: VoiceTurn[] = [];
        // the keyboard's layer as Voice.ets keeps it: what it showed just after the lift, the talk still held
        const shown: HeldShown = { status: '', level: 0, cancelling: false };
        const layer = new VoiceHeld();
        let afterLift = '';
        let mic = true;
        let liftAt = 0;
        let recognizingAt = 0;
        let endAt = 0;
        let said = '';
        const ended = new Promise<void>((done: () => void) => {
          onTurns = () => {
            for (const t of v.turn(null, NOWHERE)) {
              turns.push(t);
              if (t.kind === 'status') {
                layer.status(shown, t.text);
              } else if (t.kind === 'level') {
                layer.level(shown, t.level);
              }
              if (t.kind === 'status' && t.text === '识别中…' && recognizingAt === 0) {
                recognizingAt = Date.now();
              } else if (t.kind === 'stopMic') {
                mic = false;
              } else if (t.kind === 'end') {
                endAt = Date.now();
                said = t.text;
                mic = false;
                done();
              }
            }
          };
        });
        const held: VoiceTalk = {
          endMark: 'Auto', sensitivity: 'Normal', marksAsSpaces: false, unitSymbols: false, writing: '', habits: true, hold: 300
        };
        expect(v.begin(null, root, FIELD, true, held)).assertTrue();
        layer.began(true);
        expect(v.holding()).assertTrue();
        const start = Date.now();
        const silence = new ArrayBuffer(BLOCK);
        for (let n = 0, at = 0; mic && n < 600; n++) {
          const wait = start + 100 * n - Date.now();
          if (wait > 0) {
            await new Promise<void>((r: () => void) => setTimeout(r, wait));
          }
          if (at < pcm.byteLength) {
            v.pcm(pcm.slice(at, Math.min(at + BLOCK, pcm.byteLength)));
            at += BLOCK;
            continue;
          }
          if (liftAt === 0) {
            liftAt = Date.now();
            v.press('lift');
            layer.lift(shown);
            // the old layer hid every line while holding(), which stays true till the talk ends
            if (v.holding()) {
              afterLift = shown.status;
            }
          }
          v.pcm(silence);
        }
        await ended;
        const typed = turns.filter((t: VoiceTurn) => t.kind === 'commit').map((t: VoiceTurn) => t.text).join('');
        hilog.info(0x5970, 'youmo',
          'voice test held: pack %{public}s, the lift to 识别中… %{public}d ms, to the end %{public}d ms, %{public}d typed',
          packFile, recognizingAt - liftAt, endAt - liftAt, typed.length);
        // a talk ended before its lift fails saying what ended it
        expect(`${talk} ${liftAt > 0} ${said}`).assertEqual(`${talk} true `);
        expect(typed.length > 0).assertTrue();
        expect(afterLift).assertEqual('识别中…');
        expect(recognizingAt > 0).assertTrue();
        expect(recognizingAt - liftAt < 200).assertTrue();
        // the capture's 0.3 s tail and the last part's recognizing: 0.5 s measured here
        expect(endAt - liftAt < 3000).assertTrue();
        // where the models were loaded to run, for the settings page's last talk
        expect(voiceCpu()?.threads ?? 0).assertLarger(0);
      }
      v.letGo();
      voiceDelete(root);
    });
  });
}
