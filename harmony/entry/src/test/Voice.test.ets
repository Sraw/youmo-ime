import { describe, expect, it } from '@ohos/hypium';
import { VoiceDone, voiceDoneSaid, VoiceImports, VoiceRun } from '../main/ets/common/VoiceImports';
import { RECOGNIZING, VoiceHeld } from '../main/ets/common/VoiceHeld';
import { writingDeleteAllSaid, writingEntry, writingExportName, writingUnreadSaid } from '../main/ets/common/VoiceWriting';

class Run implements VoiceRun {
  cancelled: boolean = false;
  asked: number[] = [];
  end: (done: VoiceDone) => void = () => {};

  run(_fd: number, offset: number, length: number, _root: string, _free: number): Promise<VoiceDone> {
    this.asked = [offset, length];
    return new Promise<VoiceDone>((done: (made: VoiceDone) => void) => {
      this.end = done;
    });
  }

  progress(): number {
    return 0.5;
  }

  cancel(): void {
    this.cancelled = true;
  }
}

function done(outcome: string, engine: string, version: number, said: string = ''): VoiceDone {
  return { outcome: outcome, engine: engine, version: version, replaced: '', said: said };
}

export default function voiceTest() {
  describe('Voice', () => {
    // Android's VoiceSession.finish: at the lift 识别中… at once, not the hold's hint till the text is in
    it('a_held_talk_says_it_is_recognizing_from_the_lift', 0, () => {
      const held = new VoiceHeld();
      held.began(true);
      expect(held.status('正在听…')).assertUndefined();
      expect(held.level(0.6)).assertEqual(0.6);
      expect(held.lift()).assertEqual(RECOGNIZING);
      expect(held.level(0.6)).assertUndefined();
      expect(held.status('识别跟不上，说完会慢一些')).assertEqual('识别跟不上，说完会慢一些');
      // the next talk, tapped: its lines and its wave as they come
      held.began(false);
      expect(held.status('正在听…')).assertEqual('正在听…');
      expect(held.level(0.3)).assertEqual(0.3);
    });

    it('an_import_ends_saying_what_came_of_it', 0, () => {
      expect(voiceDoneSaid(done('imported', 'fun', 2))).assertEqual('已导入增强语音包 v2');
      expect(voiceDoneSaid(done('already', 'base', 4))).assertEqual('基础语音包 v4 已经导入过了');
      expect(voiceDoneSaid(done('cancelled', '', 0))).assertEqual('已取消，原来的语音包没动');
      expect(voiceDoneSaid(done('refused', '', 0, '空间不够'))).assertEqual('导入失败：空间不够');
    });

    it('one_voice_import_runs_at_a_time_and_no_delete_meanwhile', 0, async (end: Function) => {
      const imports = new VoiceImports();
      const run = new Run();
      let closed = 0;
      const first = imports.start(run, 3, () => {
        closed++;
      }, '/group', 1);
      expect(imports.running).assertTrue();
      expect(closed).assertEqual(1);
      // the whole file: a picked one is a pack alone
      expect(run.asked.join()).assertEqual('0,-1');
      expect(await imports.start(new Run(), 4, () => {
        closed++;
      }, '/group', 1)).assertFalse();
      expect(closed).assertEqual(2);
      let deleted = false;
      expect(imports.delete(() => {
        deleted = true;
      })).assertFalse();
      expect(deleted).assertFalse();
      imports.cancel();
      expect(run.cancelled).assertTrue();
      run.end(done('cancelled', '', 0));
      await first;
      expect(imports.running).assertFalse();
      expect(imports.packs).assertEqual(0);
      const next = new Run();
      const second = imports.start(next, 5, () => {}, '/group', 1);
      next.end(done('imported', 'base', 4));
      await second;
      expect(imports.packs).assertEqual(1);
      expect(imports.said).assertEqual('已导入基础语音包 v4');
      expect(imports.delete(() => {
        deleted = true;
      })).assertTrue();
      expect(deleted).assertTrue();
      expect(imports.packs).assertEqual(2);
      expect(imports.said).assertEqual('已删除语音包');
      end();
    });

    it('the_writing_page_says_its_rows_and_its_unread_lines', 0, () => {
      expect(writingEntry('微信', 'WeChat')).assertEqual('微信 → WeChat');
      expect(writingUnreadSaid(0)).assertEqual('');
      expect(writingUnreadSaid(2).startsWith('文件里有 2 行读不懂，没有用上。')).assertTrue();
      expect(writingDeleteAllSaid(3, 0)).assertEqual('删除全部 3 条语音写法？');
      expect(writingDeleteAllSaid(3, 2)).assertEqual('删除全部 3 条语音写法，连同读不懂的 2 行？');
      expect(writingExportName(new Date(2026, 0, 5))).assertEqual('youmo-voice-writing-2026-01-05.txt');
    });
  });
}
