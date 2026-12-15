import { hilog } from '@kit.PerformanceAnalysisKit';
import { fileIo } from '@kit.CoreFileKit';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { describe, it, expect, TestType } from '@ohos/hypium';
import { voiceLibraries } from 'libyoumo_voice.so';
import {
  Voice, voiceDelete, VoiceImport, voiceImport, voicePack, voicePackState, voiceReplacing, VoiceField, voiceStamp, voiceStartLine,
  VoiceTalk, VoiceTurn, voiceWritingEdited, voiceWritingFormat, voiceWritingImported, voiceWritingRead
} from 'libyoumo_ohos.so';
import { need } from '../harness/Strict';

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

function emptyDir(name: string): string {
  const dir = `${context().cacheDir}/${name}`;
  if (fileIo.accessSync(dir)) {
    fileIo.rmdirSync(dir);
  }
  fileIo.mkdirSync(dir);
  return dir;
}

// the voice library loads in the app's process, its C and C++ libraries linked as built (tools/build-voice.sh)
export default function voiceTest() {
  describe('Voice', () => {
    it('loads_with_its_libraries', TestType.FUNCTION, () => {
      const said = voiceLibraries();
      hilog.info(0x5970, 'youmo', 'voice: %{public}s', said);
      expect(said.startsWith('sherpa-onnx 1.13.8, onnxruntime 1.30.0, ggml CPU: ')).assertTrue();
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
          for (const t of voice!.turn(null)) {
            turns.push(t);
            if (t.kind === 'end') {
              done();
            }
          }
        });
      });
      const v = voice as Voice | undefined;
      expect(v?.begin(null, root, FIELD, false, TALK) ?? false).assertTrue();
      v?.clip(`${files}/clip.wav`);
      await ended;
      const typed = turns.filter((t: VoiceTurn) => t.kind === 'commit').map((t: VoiceTurn) => t.text).join('');
      hilog.info(0x5970, 'youmo', 'voice test typed: %{public}s', typed);
      expect(typed.length > 0).assertTrue();
      expect(turns.some((t: VoiceTurn) => t.kind === 'status' && t.text === '正在听…')).assertTrue();
      v?.letGo();
      voiceDelete(root);
      expect(voicePackState(root).state).assertEqual('missing');
    });
  });
}
