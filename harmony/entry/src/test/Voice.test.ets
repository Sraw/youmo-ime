import { describe, expect, it } from '@ohos/hypium';
import { VoiceDone, voiceDoneSaid, VoiceImports, VoiceRun } from '../main/ets/common/VoiceImports';
import type { VoiceCpu, VoiceSpeed } from 'libyoumo_ohos.so';
import { HeldShown, RECOGNIZING, VoiceHeld } from '../main/ets/common/VoiceHeld';
import { phoneLine, voiceLastLine } from '../main/ets/common/VoiceLast';
import {
  SPEED_IN_KEYBOARD, SPEED_RUNS, SpeedDesk, SpeedFile, speedOf, speedRead, SpeedRun, speedRows, speedSaid, SpeedWait, STOPPED_HIDDEN,
  STOPPED_SHORT
} from '../main/ets/common/VoiceSpeed';
import { Clock, KeyClock } from '../main/ets/ime/Touches';
import { Aside, Piece, VoiceLost } from '../main/ets/ime/VoiceLost';
import { turnedBack } from '../main/ets/common/ListUndo';
import { HUNG_LOOKS, MIC_MS, VoiceStopped } from '../main/ets/ime/VoiceStopped';
import { VoiceWait } from '../main/ets/ime/VoiceWait';
import {
  linesOf, rulesOf, writingDeleteAllSaid, writingEntry, writingExportName, writingRowKey, writingRows, WritingRule, writingUnreadSaid
} from '../main/ets/common/VoiceWriting';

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

function all(): VoiceSpeed[] {
  return SPEED_RUNS.map((r: SpeedRun) => speed(r.threads, 300, 3100, r.asked));
}

function answer(done: VoiceSpeed[], failed: string = '', busy: string = ''): SpeedFile {
  return { run: '7', done: done, failed: failed, busy: busy };
}

class OneTimer implements KeyClock {
  asked: number[] = [];
  private due: (() => void) | undefined = undefined;

  now(): number {
    return 0;
  }

  later(f: () => void, ms: number): number {
    this.asked.push(ms);
    this.due = f;
    return this.asked.length;
  }

  stop(id: number): void {
    if (id === this.asked.length) {
      this.due = undefined;
    }
  }

  run(): void {
    const f = this.due;
    this.due = undefined;
    f?.();
  }
}

const whole = (text: string): string => text;

// as Rust's voiceRestOf for what is heard the same: the marks are not in the preview
function lacks(text: string, shown: string): string {
  let at = 0;
  for (let left = shown.length; left > 0 && at < text.length; at++) {
    left -= '，。'.includes(text.charAt(at)) ? 0 : 1;
  }
  const rest = text.substring(at);
  return rest === '。' || rest === '，' ? '' : rest;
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

    // @Uat("VO-98")
    it('speak_now_is_felt_once_a_talk_and_not_in_the_cancel_zone', 0, () => {
      const shown: HeldShown = { status: '', level: 0, cancelling: false };
      const held = new VoiceHeld();
      for (const tapped of [false, true]) {
        held.began(!tapped);
        expect(['准备中…', '加载中…', '正在听…', '麦克风没有声音', '正在听…'].map((l: string) => held.status(shown, l)).join())
          .assertEqual('false,false,true,false,false');
      }
      // slid up before it: felt as the finger is back
      held.began(true);
      expect(held.zone(shown, true)).assertFalse();
      expect(shown.cancelling).assertTrue();
      expect(held.status(shown, '正在听…')).assertFalse();
      expect([held.zone(shown, false), held.zone(shown, true), held.zone(shown, false)].join()).assertEqual('true,false,false');
      // let go first
      held.began(true);
      held.lift(shown);
      expect(held.status(shown, '正在听…')).assertFalse();
    });

    it('the_last_talk_is_a_line_to_screenshot', 0, () => {
      const cpu: VoiceCpu = { threads: 1, allowed: '0-15', mhz: '3100×1 2700×2 2200×4 1750×2', qos: 5 };
      const at = new Date(2026, 11, 7, 9, 5);
      expect(voiceLastLine(at, 4230, 12040, '松手', cpu)).assertEqual(
        '12月7日 09:05 · 说话 4.2 s · 松手到出字 12.0 s · 线程 1 · 允许的核 0-15（最高 3100×1 2700×2 2200×4 1750×2 MHz） · qos 5');
      const unread: VoiceCpu = { threads: 1, allowed: '0-3', mhz: '', qos: -1 };
      expect(voiceLastLine(at, 900, -1, '点停', unread)).assertEqual(
        '12月7日 09:05 · 说话 0.9 s · 点停到出字 没出字 · 线程 1 · 允许的核 0-3（主频读不到） · qos 没设上');
      expect(voiceLastLine(at, 900, 350, '停下', null)).assertEqual('12月7日 09:05 · 说话 0.9 s · 停下到出字 0.3 s · 线程和核没读到');
    });

    it('the_phones_state_is_a_line_with_the_last_talk', 0, () => {
      expect(phoneLine(601, 3)).assertEqual('手机：电源模式 省电 · 温度 热');
      expect(phoneLine(-1, -1)).assertEqual('手机：电源模式 读不到 · 温度 读不到');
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

    it('a_decode_cut_short_is_told_as_too_slow', 0, () => {
      expect(speedRows([speed(1, 600, 3100), speed(2, -1, 560)], [])[1].join('|')).assertEqual('解码 毫秒 · App|600|太慢||||');
      expect(speedOf([speed(1, -1, 560)])).assertContain('增强包');
    });

    it('the_keyboard_measures_one_asking_while_the_app_asks_on', 0, () => {
      const desk = new SpeedDesk();
      expect(desk.asked('1', 0, false).measure).assertTrue();
      // the same asking again, every two seconds: it is measured once
      const again = desk.asked('1', 2000, false);
      expect(again.measure || again.stop || again.busy.length > 0).assertFalse();
      expect(desk.goesOn(9000)).assertTrue();
      desk.measured(all());
      desk.over('');
      expect(desk.answer().done.length).assertEqual(SPEED_RUNS.length);
      expect(desk.answer().failed).assertEqual('');
      expect(desk.asked('1', 10000, false).measure).assertFalse();
      expect(desk.asked('2', 12000, false).measure).assertTrue();
      expect(desk.answer().done.length).assertEqual(0);
    });

    it('the_keyboard_stops_once_the_page_is_left_or_the_app_is_silent', 0, () => {
      const desk = new SpeedDesk();
      desk.asked('1', 0, false);
      expect(desk.asked('', 1000, false).stop).assertTrue();
      expect(desk.goesOn(1000)).assertFalse();
      // an asking sent before the page was left begins nothing
      expect(desk.asked('1', 1100, false).measure).assertFalse();
      expect(desk.goesOn(1100)).assertFalse();
      desk.over('');
      desk.asked('2', 2000, false);
      expect(desk.goesOn(10000)).assertTrue();
      expect(desk.goesOn(10001)).assertFalse();
      expect(desk.answer().failed).assertEqual(STOPPED_SHORT);
    });

    it('the_users_talk_comes_before_the_measuring', 0, () => {
      const desk = new SpeedDesk();
      expect(desk.talk()).assertFalse();
      const busy = desk.asked('1', 0, true);
      expect(busy.measure).assertFalse();
      expect(busy.busy).assertContain('正在听你说话');
      expect(desk.asked('1', 2000, false).measure).assertTrue();
      desk.measured([speed(1, 300, 3100)]);
      expect(desk.talk()).assertTrue();
      expect(desk.goesOn(2500)).assertFalse();
      // what the stopped run was refused with says less than who stopped it
      desk.over('测速停了');
      expect(desk.answer().failed).assertContain('你在键盘上说话了');
      expect(desk.answer().done.length).assertEqual(1);
      expect(desk.talk()).assertFalse();
    });

    it('the_keyboard_hidden_ends_the_measuring', 0, () => {
      const desk = new SpeedDesk();
      expect(desk.hidden()).assertFalse();
      desk.asked('1', 0, false);
      desk.measured([speed(1, 300, 3100)]);
      expect(desk.hidden()).assertTrue();
      expect(desk.goesOn(500)).assertFalse();
      desk.over('测速停了');
      expect(desk.answer().failed).assertEqual(STOPPED_HIDDEN);
      expect(desk.answer().done.length).assertEqual(1);
      // a talk stopped it first: the keyboard hidden after says nothing else
      desk.asked('2', 1000, false);
      desk.talk();
      expect(desk.hidden()).assertFalse();
      expect(desk.answer().failed).assertContain('你在键盘上说话了');
    });

    it('a_next_asking_ends_the_one_on_and_waits_for_it', 0, () => {
      const desk = new SpeedDesk();
      desk.asked('1', 0, false);
      const next = desk.asked('2', 1000, false);
      expect(next.stop).assertTrue();
      expect(next.measure).assertFalse();
      expect(next.busy).assertContain('收尾');
      desk.over('测速停了');
      expect(desk.asked('2', 3000, false).measure).assertTrue();
      desk.over('语音模型载入失败');
      expect(desk.answer().failed).assertEqual('键盘里没测成：语音模型载入失败');
    });

    it('the_page_says_what_the_keyboard_is_at_while_it_waits', 0, () => {
      const wait = new SpeedWait(0);
      expect(wait.look(undefined, 500)).assertFalse();
      expect(wait.look(answer([], '', '键盘正在听你说话'), 1000)).assertFalse();
      expect(wait.said).assertEqual('键盘正在听你说话');
      // a talk a minute long, then its turn: a run has its own time from there
      expect(wait.look(answer([]), 80000)).assertFalse();
      expect(wait.said).assertEqual(SPEED_IN_KEYBOARD);
      expect(wait.look(answer([speed(1, 300, 3100)]), 160000)).assertFalse();
      expect(wait.look(undefined, 161000)).assertFalse();
      expect(wait.look(answer(all()), 200000)).assertTrue();
      expect(wait.stopped).assertEqual('');
    });

    it('the_page_stops_waiting_saying_why', 0, () => {
      const silent = new SpeedWait(0);
      expect(silent.look(undefined, 15000)).assertFalse();
      expect(silent.look(undefined, 15001)).assertTrue();
      expect(silent.stopped).assertContain('没有回应');
      const busy = new SpeedWait(0);
      busy.look(answer([], '', '键盘正在听你说话'), 1000);
      expect(busy.look(answer([], '', '键盘正在听你说话'), 91001)).assertTrue();
      expect(busy.stopped).assertContain('一直忙着');
      const long = new SpeedWait(0);
      long.look(answer([]), 1000);
      expect(long.look(answer([]), 91001)).assertTrue();
      expect(long.stopped).assertContain('没有测完');
      const talked = new SpeedWait(0);
      expect(talked.look(answer([speed(1, 300, 3100)], '你在键盘上说话了'), 1000)).assertTrue();
      expect(talked.stopped).assertEqual('你在键盘上说话了');
    });

    it('the_enhanced_packs_one_thread_is_told_by_its_parts', 0, () => {
      const one = speed(1, 600, 2800);
      one.parts = [300.4, 160, 139.6];
      expect(speedSaid('键盘', [one])).assertEqual('键盘：读内存 20.0 GB/s · 1 线程 编码 300 提示 160 出字 140');
      expect(speedOf([one])).assertEqual('增强包，每次 2.6 秒的音 · CPU asimddp,i8mm');
    });

    it('the_keyboards_speeds_are_read_for_the_asking_alone', 0, () => {
      const text = JSON.stringify({ run: '7', done: [speed(1, 300, 3100)], failed: '', busy: '' });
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

    it('a_stopped_talks_microphone_closes_by_itself_and_a_hung_one_is_given_up_once', 0, () => {
      const was = Clock.current;
      const clock = new OneTimer();
      Clock.current = clock;
      const did: string[] = [];
      let beats = 7;
      const stopped = new VoiceStopped();
      stopped.began(() => {
        did.push('closed');
      }, () => beats, () => {
        did.push('gave up');
      });
      expect(did.length).assertEqual(0);
      for (let i = 1; i < HUNG_LOOKS; i++) {
        clock.run();
      }
      expect(did.join()).assertEqual('closed');
      // the first look after a process stopped a while found it no further, the next one does
      beats++;
      for (let i = 0; i < HUNG_LOOKS; i++) {
        clock.run();
      }
      expect(did.join()).assertEqual('closed');
      clock.run();
      expect(did.join()).assertEqual('closed,gave up');
      expect(clock.asked.every((ms: number) => ms === MIC_MS)).assertTrue();
      const asked = clock.asked.length;
      clock.run();
      expect(clock.asked.length).assertEqual(asked);
      Clock.current = was;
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

    // @Uat("WD-131")
    it('rulesAllDeletedComeBackWithTheLinesNotRead', 0, () => {
      const rule = (said: string): WritingRule => ({ said: said, written: 'x', afterNumber: false });
      const before = writingRows([rule('甲'), rule('乙')], ['乱行', '乙']);
      // one added since stays
      const back = turnedBack(before, [], writingRows([rule('丙')], []), writingRowKey);
      expect(rulesOf(back).map((r: WritingRule) => r.said).sort().join()).assertEqual('丙,乙,甲');
      expect(linesOf(back).join()).assertEqual('乱行,乙');
    });

    // when the end of a talk tells that the field left took something said with it
    it('whatATalksEndTellsOfTheFieldLeft', 0, () => {
      // [why, the talk's turns, what its layer showed at the end, told]
      const rows: [string, (l: VoiceLost) => void, string, boolean][] = [
        ['kept in its field, and only hidden', () => {}, '今天', false],
        ['left with what only the layer showed', (l: VoiceLost) => l.leave(), '今天', true],
        ['left with nothing heard', (l: VoiceLost) => l.leave(), '', false],
        ['some of it typed', (l: VoiceLost) => {
          l.took('今天', true);
          l.leave();
        }, '很好', false],
        ['shown in the field as its preview, off the field while it is left', (l: VoiceLost) => {
          l.composes('今天');
          l.leave();
          l.composes('');
        }, '今天', false],
        ['the talk gone with the field, a password\'s say', (l: VoiceLost) => {
          l.leave();
          l.dropped();
        }, '今天', false],
        ['the field refused it', (l: VoiceLost) => {
          l.took('今天', false);
        }, '', true],
        ['refused, then a later text went in', (l: VoiceLost) => {
          l.took('今天', false);
          l.took('很好', true);
        }, '', true],
        ['put aside, then a later text went in', (l: VoiceLost) => {
          l.took('今天', false, whole, { text: '今天', field: '', since: { typed: '', deleted: 0, other: false, stood: false, thrown: [], lacked: false, sent: false } });
          l.took('很好', true);
        }, '', true]
      ];
      const wrong = rows.map((r: [string, (l: VoiceLost) => void, string, boolean]) => {
        const l = new VoiceLost();
        l.began();
        r[1](l);
        const told = l.ended(r[2]);
        return told === r[3] ? '' : `${r[0]}: ${told}`;
      }).filter((w: string) => w.length > 0);
      expect(wrong.join('\n')).assertEqual('');
      // what the next field is offered
      const shown = new VoiceLost();
      shown.began();
      shown.leave();
      shown.ended('今天');
      const refused = new VoiceLost();
      refused.began();
      refused.took('很好', false);
      refused.leave();
      refused.refusedLeaving();
      expect(shown.text + refused.text).assertEqual('今天很好');
      refused.began();
      expect(refused.text).assertEqual('');
      // some of it typed or shown, then heard on the layer alone (text selected, the preview taken off)
      const after = new VoiceLost();
      after.began();
      after.took('今天', true);
      after.composes('今天');
      after.takenOff();
      after.untyped('很好', whole);
      after.leave();
      expect(after.ended('今天很好')).assertTrue();
      expect(after.text).assertEqual('很好');
      // still in the field as its preview: it stays there
      const left = new VoiceLost();
      left.began();
      left.composes('很好');
      left.untyped('', whole);
      left.leave();
      expect(left.refusedLeaving() || left.ended('很好')).assertFalse();
      // cancelled as the field goes
      const cancelled = new VoiceLost();
      cancelled.began();
      cancelled.untyped('很好', whole);
      cancelled.leave();
      cancelled.dropped();
      expect(cancelled.refusedLeaving() || cancelled.ended('很好')).assertFalse();
    });

    // @Uat("VO-121")
    it('aRefusedTextsRestIsOfferedAfterItsPreviewAndCountsAsTyped', 0, () => {
      const said = (turns: (l: VoiceLost) => void): string => {
        const l = new VoiceLost();
        l.began();
        turns(l);
        const told = l.ended('今天天气不错');
        return `${told ? l.text : '-'} ${l.typed}`;
      };
      // hidden: the field gone with the preview in it, before the talk's text came
      expect(said((l: VoiceLost) => {
        l.composes('今天天');
        l.took('今天天气', false, lacks);
        l.took('不错', false, lacks);
      })).assertEqual('气不错 true');
      // in two pieces, the first all in the preview
      expect(said((l: VoiceLost) => {
        l.composes('今天天气不错下午一');
        l.took('今天天气不错，', false, lacks);
        l.composes('');
        l.took('下午一起去公园吧。', false, lacks);
      })).assertEqual('起去公园吧。 true');
      // and one not typed yet as the field was left
      expect(said((l: VoiceLost) => {
        l.composes('今天天');
        l.took('今天天气', false, lacks);
        l.untyped('不错', lacks);
        l.leave();
      })).assertEqual('气不错 true');
      const leaves = new VoiceLost();
      leaves.began();
      leaves.leave();
      leaves.took('今天', false, lacks);
      leaves.untyped('很好', lacks);
      expect(`${leaves.refusedLeaving()} ${leaves.text}`).assertEqual('true 今天很好');
      expect(said((l: VoiceLost) => {
        l.composes('今天天气');
        l.took('今天天气。', false, lacks);
      })).assertEqual('- true');
      expect(said((l: VoiceLost) => l.took('今天', false))).assertEqual('今天 false');
      // another field: the old one keeps its preview
      expect(said((l: VoiceLost) => {
        l.composes('今天天');
        l.untyped('今天天气', lacks);
        l.leave();
      })).assertEqual('气 true');
      expect(said((l: VoiceLost) => {
        l.composes('今天天');
        l.leave();
        l.composes('');
      })).assertEqual('- true');
      // composed as it was left, and then its text
      const l = new VoiceLost();
      l.began();
      l.leave();
      l.composes('今');
      expect(l.shown).assertEqual('今');
    });

    // @Uat("VO-121")
    it('eachRefusedPieceIsToldWithWhatIsKnownOfItAlone', 0, () => {
      const aside = (text: string): Aside => {
        return { text: text, field: 'a', since: { typed: '', deleted: 0, other: false, stood: false, thrown: [], lacked: false, sent: false } };
      };
      // [why, the talk's turns, the pieces offered: in brackets what each may yet go in as]
      const rows: [string, (l: VoiceLost) => void, string][] = [
        ['one certain, one that may go in late', (l: VoiceLost) => {
          l.took('今天', false);
          l.took('很好', false, whole, aside('很好'));
        }, '今天+很好(很好)'],
        ['the other way round', (l: VoiceLost) => {
          l.took('今天', false, whole, aside('今天'));
          l.took('很好', false);
        }, '今天(今天)+很好'],
        ['two that may go in late, or one of them', (l: VoiceLost) => {
          l.took('今天', false, whole, aside('今天'));
          l.took('很好', false, whole, aside('很好'));
        }, '今天(今天)+很好(很好)'],
        ['refused before one that went in, and after it', (l: VoiceLost) => {
          l.took('今天', false);
          l.took('天气', true);
          l.took('很好', false);
        }, '今天+很好'],
        ['one that may go in late before one that went in', (l: VoiceLost) => {
          l.took('今天', false, whole, aside('今天'));
          l.took('天气', true);
        }, '今天(今天)'],
        ['refused before one that went in, the field changed after it', (l: VoiceLost) => {
          l.took('今天', false);
          l.took('天气', true);
          l.untyped('很好', whole);
          l.leave();
        }, '今天+很好'],
        ['the preview left in the field has the first and some of the second', (l: VoiceLost) => {
          l.composes('今天很');
          l.took('今天', false, lacks);
          l.took('很好', false, lacks, aside('很好'));
        }, '好(很好)'],
        ['the field changed under the talk, its preview taken off it', (l: VoiceLost) => {
          l.took('今天', true);
          l.composes('很');
          l.untyped('很好', lacks);
          l.stays(false);
          l.leave();
          l.composes('');
        }, '很好'],
        ['refused with its preview shown and seen not to be there, then the field changed', (l: VoiceLost) => {
          l.composes('今天');
          l.took('今天', false, whole);
          l.composes('很');
          l.untyped('很好', lacks);
          l.leave();
        }, '今天+好'],
        ['the same, that preview taken off it', (l: VoiceLost) => {
          l.composes('今天');
          l.took('今天', false, whole);
          l.composes('很');
          l.untyped('很好', lacks);
          l.stays(false);
          l.leave();
        }, '今天+很好'],
        ['refused as the field changed, the preview that had it taken off after', (l: VoiceLost) => {
          l.composes('今天');
          l.took('今天', false, lacks);
          l.composes('今天');
          l.untyped('天气', lacks);
          l.stays(false);
          l.leave();
        }, '今天+天气'],
        ['the same, what it had not typed told only as it leaves', (l: VoiceLost) => {
          l.composes('今天');
          l.took('今天', false, lacks);
          l.stays(false);
          l.leave();
          l.untyped('天气', lacks);
        }, '今天+天气'],
        ['all of it in the preview taken off', (l: VoiceLost) => {
          l.composes('今天天气');
          l.untyped('今天天气', lacks);
          l.stays(false);
          l.leave();
        }, '今天天气'],
        ['a password\'s by then', (l: VoiceLost) => {
          l.composes('今天天气');
          l.untyped('今天天气', lacks);
          l.stays(true);
          l.leave();
        }, '']
      ];
      const wrong = rows.map((r: [string, (l: VoiceLost) => void, string]) => {
        const l = new VoiceLost();
        l.began();
        r[1](l);
        const told = l.refusedLeaving() || l.ended('');
        const pieces = l.offered().map((p: Piece) => `${p.text}${p.aside === undefined ? '' : `(${p.aside.text})`}`).join('+');
        return told && pieces === r[2] ? '' : `${r[0]}: ${told} ${pieces}`;
      }).filter((w: string) => w.length > 0);
      expect(wrong.join('\n')).assertEqual('');
    });

    // @Uat("VO-96")
    it('aFieldChangedUnderATalkIsWaitedForTillItIsKnownWhichItIs', 0, () => {
      const system = Clock.current;
      // [why, what the field tells and the talk does, what is done]
      const rows: [string, string[], string][] = [
        ['another field starts after its attributes: the preview stays in the last', ['changed', 'started', 'waited'], 'left'],
        ['another starts with none told', ['started', 'waited'], 'left'],
        ['the same again', ['changed', 'same', 'waited'], 'back'],
        ['the same all along', ['same', 'waited'], ''],
        ['changed twice: once, from the first', ['changed', 'changed', 'waited', 'waited'], 'stays'],
        ['the talk ends, or the field, before it is known', ['changed', 'over', 'waited'], 'over'],
        ['and after', ['changed', 'waited', 'over'], 'stays'],
        ['and with nothing changed', ['over'], ''],
        ['the next change is waited for anew', ['changed', 'same', 'changed', 'waited'], 'back stays']
      ];
      const wrong = rows.map((r: [string, string[], string]) => {
        const did: string[] = [];
        const clock = new OneTimer();
        Clock.current = clock;
        const wait = new VoiceWait();
        r[1].forEach((what: string) => {
          if (what === 'waited') {
            clock.run();
          } else if (what === 'over') {
            did.push(wait.over() ? 'over' : '');
          } else {
            did.push(wait.told(what === 'same', what === 'started', () => {
              did.push('stays');
            }));
          }
        });
        const got = did.filter((d: string) => d.length > 0).join(' ');
        return got === r[2] && clock.asked.every((ms: number) => ms === 300) ? '' : `${r[0]}: ${got}, waits of ${clock.asked.join()} ms`;
      }).filter((w: string) => w.length > 0);
      Clock.current = system;
      expect(wrong.join('\n')).assertEqual('');
    });

    // leaving, it is kept for the next field's start: a field that stays has none, so there it is said at once
    // @Uat("VO-96")
    it('onlyAFieldThatGoesKeepsItForTheNextStart', 0, () => {
      const leaving = (stays: boolean): boolean => {
        const l = new VoiceLost();
        l.began();
        l.took('今天', false);
        l.leave(stays);
        const kept = l.leaving;
        // told either way
        expect(l.refusedLeaving()).assertTrue();
        return kept;
      };
      expect(leaving(false)).assertTrue();
      expect(leaving(true)).assertFalse();
    });

    // @Uat("VO-121")
    it('whatAPrivateFieldRefusedIsSaidButNotOffered', 0, () => {
      const offered = (privately: boolean): string => {
        const l = new VoiceLost();
        l.began(privately);
        l.took('今天', false);
        const told = l.ended('');
        return `${told} ${l.offered().map((p: Piece) => p.text).join('+')} ${l.offered().length}`;
      };
      expect(offered(false)).assertEqual('true 今天 0');
      expect(offered(true)).assertEqual('true  0');
    });

    it('whatWasToldAtTheLeavingIsNotToldAtTheTalksEnd', 0, () => {
      const l = new VoiceLost();
      l.began();
      l.leave();
      l.took('今天', false);
      expect(l.refusedLeaving()).assertTrue();
      l.leaving = false;
      expect(l.ended('今天')).assertFalse();
      // the next talk starts anew
      l.took('今天', false);
      l.began();
      expect(l.ended('')).assertFalse();
    });
  });
}
