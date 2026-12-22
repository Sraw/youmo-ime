import { describe, expect, it } from '@ohos/hypium';
import { VoiceDone, voiceDoneSaid, VoiceImports, VoiceRun } from '../main/ets/common/VoiceImports';
import type { VoiceCpu, VoiceSpeed } from 'libyoumo_ohos.so';
import { HeldShown, RECOGNIZING, VoiceHeld } from '../main/ets/common/VoiceHeld';
import { phoneLine, voiceLastLine } from '../main/ets/common/VoiceLast';
import { SPEED_RUNS, SpeedRun, speedOf, speedRead, speedRows, speedRuns, speedSaid } from '../main/ets/common/VoiceSpeed';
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

function speed(threads: number, decode: number, mhz: number, asked: boolean = false): VoiceSpeed {
  return {
    threads: threads, asked: asked, load: 520, decode: decode, parts: [0, 0, 0], own: 0.98, others: 1.9, mhz: mhz,
    round: 55, wake: threads === 1 ? 0 : 30, memory: threads === 1 ? 20 : 0,
    asks: asked ? 6 : 0, asksQos: asked ? 5 : -1, cpu: 'asimddp,i8mm'
  };
}

export default function voiceTest() {
  describe('Voice', () => {
    // Android's VoiceSession.finish: at the lift 识别中… at once, not the hold's hint till the text is in
    it('a_held_talk_says_it_is_recognizing_from_the_lift', 0, () => {
      const shown: HeldShown = { status: '', level: 0, cancelling: false };
      const held = new VoiceHeld();
      held.began(true);
      held.status(shown, '正在听…');
      expect(shown.status).assertEqual('');
      held.level(shown, 0.6);
      expect(shown.level).assertEqual(0.6);
      shown.cancelling = true;
      // let go, the talk still held (Voice.holding()) till it ends: the layer says so at once
      held.lift(shown);
      expect(shown.status).assertEqual(RECOGNIZING);
      expect(shown.level).assertEqual(0);
      expect(shown.cancelling).assertFalse();
      held.level(shown, 0.6);
      expect(shown.level).assertEqual(0);
      // the run's own recognizing, and a notice of Fun-ASR's
      held.status(shown, RECOGNIZING);
      expect(shown.status).assertEqual(RECOGNIZING);
      held.status(shown, '识别跟不上，说完会慢一些');
      expect(shown.status).assertEqual('识别跟不上，说完会慢一些');
      // the next talk, tapped: its lines and its wave as they come
      held.began(false);
      held.status(shown, '正在听…');
      expect(shown.status).assertEqual('正在听…');
      held.level(shown, 0.3);
      expect(shown.level).assertEqual(0.3);
    });

    it('a_line_of_the_listening_dequeued_after_the_lift_does_not_cover_recognizing', 0, () => {
      const shown: HeldShown = { status: '', level: 0, cancelling: false };
      const held = new VoiceHeld();
      for (const line of ['正在听…', '准备中…', '加载中…', '麦克风没有声音']) {
        held.began(true);
        held.lift(shown);
        held.status(shown, line);
        expect(`${line} ${shown.status}`).assertEqual(`${line} ${RECOGNIZING}`);
      }
      // a tapped talk's are its own
      held.began(false);
      held.status(shown, '麦克风没有声音');
      expect(shown.status).assertEqual('麦克风没有声音');
    });

    it('the_last_talk_is_a_line_to_screenshot', 0, () => {
      const cpu: VoiceCpu = { threads: 1, allowed: '0-15', mhz: '3100×1 2700×2 2200×4 1750×2', qos: 5 };
      expect(voiceLastLine(4230, 12040, true, cpu)).assertEqual(
        '说话 4.2 s · 松手到出字 12.0 s · 线程 1 · 允许的核 0-15（最高 3100×1 2700×2 2200×4 1750×2 MHz） · qos 5');
      const unread: VoiceCpu = { threads: 1, allowed: '0-3', mhz: '', qos: -1 };
      expect(voiceLastLine(900, -1, false, unread)).assertEqual(
        '说话 0.9 s · 点停到出字 没出字 · 线程 1 · 允许的核 0-3（主频读不到） · qos 没设上');
      expect(voiceLastLine(900, 350, true, null)).assertEqual('说话 0.9 s · 松手到出字 0.3 s · 线程和核没读到');
    });

    it('the_phones_state_is_a_line_with_the_last_talk', 0, () => {
      expect(phoneLine(601, 3)).assertEqual('手机：电源模式 省电 · 温度 热');
      expect(phoneLine(-1, -1)).assertEqual('手机：电源模式 读不到 · 温度 读不到');
    });

    // the App's page left or the user wanting to talk: the keyboard's 测速 ends after the run it is on, voice free
    it('a_stopped_speed_test_runs_no_more_after_the_run_it_is_on', 0, async (end: Function) => {
      let stop = false;
      const told: number[] = [];
      const done = await speedRuns(async (r: SpeedRun) => {
        stop = told.length === 1;
        return r.threads;
      }, (d: number[]) => {
        told.push(d.length);
      }, () => stop);
      expect(told.join(',')).assertEqual('1,2');
      expect(done.length).assertEqual(2);
      const all = await speedRuns(async (r: SpeedRun) => r.threads, (d: number[]) => {}, () => false);
      expect(all.length).assertEqual(SPEED_RUNS.length);
      end();
    });
    it('the_speeds_are_rows_of_the_app_and_the_keyboard', 0, () => {
      const app = [speed(1, 300, 3100), speed(3, 150, 2700), speed(3, 140, 2800, true)];
      const keyboard = [speed(1, 310, 3100)];
      const rows = speedRows(app, keyboard).map((r: string[]) => r.join('|'));
      expect(rows[0]).assertEqual('线程数|1|2|3|4|2优|3优');
      expect(rows[1]).assertEqual('解码 毫秒 · App|300||150|||140');
      expect(rows[2]).assertEqual('解码 毫秒 · 键盘|310|||||');
      expect(rows[3]).assertEqual('装模型 秒 · App|0.5||0.5|||0.5');
      expect(rows[6]).assertEqual('空转 MHz · 键盘|3100|||||');
      expect(rows[7]).assertEqual('碰头 微秒 · App|55||55|||55');
      expect(rows[9]).assertEqual('叫醒 微秒 · App|0||30|||30');
      expect(rows.length).assertEqual(11);
      expect(speedSaid('App', app)).assertEqual(
        'App：读内存 20.0 GB/s · 3 线程 主 98% 帮手 1.9 个核 · 3优 主 98% 帮手 1.9 个核 · 6 个线程 qos 5');
      expect(speedSaid('键盘', keyboard)).assertEqual('键盘：读内存 20.0 GB/s');
      expect(speedSaid('键盘', [])).assertEqual('');
      expect(speedOf(app)).assertEqual('基础包，每块 1.92 秒的音 · CPU asimddp,i8mm');
      expect(speedOf([])).assertEqual('');
    });

    it('the_enhanced_packs_one_thread_is_told_by_its_parts', 0, () => {
      const one = speed(1, 600, 2800);
      one.parts = [300.4, 160, 139.6];
      expect(speedSaid('键盘', [one])).assertEqual('键盘：读内存 20.0 GB/s · 1 线程 编码 300 提示 160 出字 140');
      expect(speedOf([one])).assertEqual('增强包，每次 2.6 秒的音 · CPU asimddp,i8mm');
    });

    it('the_keyboards_speeds_are_read_for_the_asking_alone', 0, () => {
      const text = JSON.stringify({ run: '7', done: [speed(1, 300, 3100)], failed: '' });
      expect(speedRead(text, '7')?.done.length).assertEqual(1);
      expect(speedRead(text, '8')).assertUndefined();
      // read while the keyboard writes it
      expect(speedRead(text.substring(0, 20), '7')).assertUndefined();
      expect(speedRead('', '7')).assertUndefined();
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
