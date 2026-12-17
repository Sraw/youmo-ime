// 测速's answers as the voice settings page shows them: the same work in the App and in the keyboard side by side, one
// screenshot telling a slow phone from a slow keyboard.
import type { VoiceSpeed } from 'libyoumo_ohos.so';

/** One measurement: on how many threads, and whether the helpers ask for the first one's priority. */
export interface SpeedRun {
  threads: number;
  asked: boolean;
}

export const SPEED_RUNS: SpeedRun[] = [
  { threads: 1, asked: false }, { threads: 2, asked: false }, { threads: 3, asked: false }, { threads: 4, asked: false },
  { threads: 2, asked: true }, { threads: 3, asked: true }
];

/** The keyboard's answer to the App's asking numbered run, in the data group: what it has measured so far; failed: why
 *  it stopped, for the page to say; busy: why it has not begun, asked again meanwhile. */
export interface SpeedFile {
  run: string;
  done: VoiceSpeed[];
  failed: string;
  busy: string;
}

/** The file's, undefined for another asking's or one half written. */
export function speedRead(text: string, run: string): SpeedFile | undefined {
  try {
    const read = JSON.parse(text) as SpeedFile;
    return read.run === run ? read : undefined;
  } catch (e) {
    return undefined;
  }
}

const BUSY_TALKING = '键盘正在听你说话，说完就接着测…';
const BUSY_ENDING = '键盘在收尾上一次测速，马上就好…';
export const STOPPED_TALK = '你在键盘上说话了，测速停了：说完可以再测一次';
export const STOPPED_HIDDEN = '键盘收起了，测速停了：要测就再点一次开始';
export const STOPPED_LEFT = '离开了这一页，测速停了：要测就再点一次开始';
// the page gone says its own; whoever still reads this is on it, the keyboard closed or an asking come late
export const STOPPED_SHORT = '测速中断了：要测就再点一次开始';
export const SPEED_IN_APP = '正在 App 里测，别离开这一页…';
export const SPEED_IN_KEYBOARD = '正在键盘里测，别收起键盘…';
const NO_ANSWER = '键盘没有回应：先把幽默输入法设成当前键盘，再测一次';
const LONG_BUSY = '键盘一直忙着，过一会儿再测一次';
const LONG_RUN = '键盘测了很久没有测完';
// the App asks every two seconds while its page waits: one silent this long is gone, closed or stopped by the system
const GONE_MS = 8000;
// a keyboard up and listening answers at once; one still opening hears a later asking
const ANSWER_MS = 15000;
// the longest one run may take on a phone decoding some seconds a block
const COUNT_MS = 90000;

/** What the keyboard does on an asking: measure it, stop what it measures, or say why neither. */
export interface SpeedAct {
  measure: boolean;
  stop: boolean;
  busy: string;
}

/** The keyboard's side of 测速: which asking it measures, and what ends that short of all: the user's talk, which always
 *  comes first, the keyboard hidden, the App gone, or its next asking. */
export class SpeedDesk {
  // the asking measured, or the last answered; '' before one
  private run: string = '';
  private done: VoiceSpeed[] = [];
  private failed: string = '';
  private measuring: boolean = false;
  private askedAt: number = 0;

  /** The App's asking [run] at [now], the same one again and again while its page waits; '' for no more. */
  asked(run: string, now: number, talking: boolean): SpeedAct {
    if (run.length > 0 && run === this.run) {
      this.askedAt = now;
      return { measure: false, stop: false, busy: '' };
    }
    if (run.length === 0 || this.measuring) {
      this.end(STOPPED_SHORT);
      return { measure: false, stop: true, busy: run.length === 0 ? '' : BUSY_ENDING };
    }
    if (talking) {
      return { measure: false, stop: false, busy: BUSY_TALKING };
    }
    this.run = run;
    this.done = [];
    this.failed = '';
    this.measuring = true;
    this.askedAt = now;
    return { measure: true, stop: false, busy: '' };
  }

  /** The user talks: whether that ends a measurement. */
  talk(): boolean {
    return this.end(STOPPED_TALK);
  }

  /** The keyboard hidden: whether that ends a measurement. */
  hidden(): boolean {
    return this.end(STOPPED_HIDDEN);
  }

  private end(why: string): boolean {
    if (!this.measuring || this.failed.length > 0) {
      return false;
    }
    this.failed = why;
    return true;
  }

  /** Whether the next of SPEED_RUNS is to be measured. */
  goesOn(now: number): boolean {
    if (now - this.askedAt > GONE_MS) {
      this.end(STOPPED_SHORT);
    }
    return this.measuring && this.failed.length === 0;
  }

  measured(done: VoiceSpeed[]): void {
    this.done = done;
  }

  /** Nothing is measured any more; [failed]: why a run failed, '' if none did. */
  over(failed: string): void {
    if (failed.length > 0) {
      this.end(`键盘里没测成：${failed}`);
    }
    this.measuring = false;
  }

  answer(): SpeedFile {
    return { run: this.run, done: this.done, failed: this.failed, busy: '' };
  }
}

/** The page's wait for the keyboard's answers. */
export class SpeedWait {
  /** What the page says meanwhile. */
  said: string = SPEED_IN_KEYBOARD;
  /** Once over short of all the runs, why. */
  stopped: string = '';
  private answered: boolean = false;
  private count: number = 0;
  private since: number;

  constructor(now: number) {
    this.since = now;
  }

  /** The file as [read] at [now], undefined with no answer in it; whether the wait is over. */
  look(read: SpeedFile | undefined, now: number): boolean {
    if (read !== undefined) {
      if (!this.answered || read.done.length !== this.count || (read.busy.length === 0 && this.said !== SPEED_IN_KEYBOARD)) {
        this.since = now;
      }
      this.answered = true;
      this.count = read.done.length;
      this.said = read.busy.length > 0 ? read.busy : SPEED_IN_KEYBOARD;
      if (read.failed.length > 0 || this.count === SPEED_RUNS.length) {
        this.stopped = read.failed;
        return true;
      }
    }
    if (now - this.since > (this.answered ? COUNT_MS : ANSWER_MS)) {
      this.stopped = !this.answered ? NO_ANSWER : this.said === SPEED_IN_KEYBOARD ? LONG_RUN : LONG_BUSY;
      return true;
    }
    return false;
  }
}

function share(v: number): string {
  return v < 0 ? '读不到' : `${Math.round(v * 100)}%`;
}

function of(done: VoiceSpeed[], r: SpeedRun): VoiceSpeed | undefined {
  return done.find((s: VoiceSpeed) => s.threads === r.threads && s.asked === r.asked);
}

/** A row's name, then a cell per run, empty where not measured yet, 太慢 where the decode was cut short; 优: the helpers
 *  of the first one's priority. */
export function speedRows(app: VoiceSpeed[], keyboard: VoiceSpeed[]): string[][] {
  const two = (name: string, cell: (s: VoiceSpeed) => number, digits: number = 0): string[][] => {
    const row = (where: string, done: VoiceSpeed[]): string[] =>
      [`${name} · ${where}`].concat(SPEED_RUNS.map((r: SpeedRun) => {
        const s = of(done, r);
        return s === undefined ? '' : cell(s) < 0 ? '太慢' : cell(s).toFixed(digits);
      }));
    return [row('App', app), row('键盘', keyboard)];
  };
  return [['线程数'].concat(SPEED_RUNS.map((r: SpeedRun) => `${r.threads}${r.asked ? '优' : ''}`))].concat(
    two('解码 毫秒', (s: VoiceSpeed) => s.decode),
    two('装模型 秒', (s: VoiceSpeed) => s.load / 1000, 1),
    two('空转 MHz', (s: VoiceSpeed) => s.mhz),
    two('碰头 微秒', (s: VoiceSpeed) => s.round),
    two('叫醒 微秒', (s: VoiceSpeed) => s.wake));
}

/** What the rows leave out of one process's, empty before its first run is done. */
export function speedSaid(name: string, done: VoiceSpeed[]): string {
  const one = of(done, { threads: 1, asked: false });
  if (one === undefined) {
    return '';
  }
  const said: string[] = [`读内存 ${one.memory.toFixed(1)} GB/s`];
  if (one.parts.some((ms: number) => ms > 0)) {
    said.push(`1 线程 编码 ${Math.round(one.parts[0])} 提示 ${Math.round(one.parts[1])} 出字 ${Math.round(one.parts[2])}`);
  }
  for (const asked of [false, true]) {
    const three = of(done, { threads: 3, asked: asked });
    if (three !== undefined) {
      const cpu = three.own < 0 ? 'CPU 时间读不到' : `主 ${share(three.own)} 帮手 ${three.others.toFixed(1)} 个核`;
      said.push(`3${asked ? '优' : ' 线程'} ${cpu}`);
    }
  }
  const asked = of(done, { threads: 3, asked: true });
  if (asked !== undefined) {
    said.push(`${asked.asks} 个线程 qos ${asked.asksQos < 0 ? '没设上' : asked.asksQos}`);
  }
  return `${name}：${said.join(' · ')}`;
}

/** Which pack was measured and the CPU's features, the same in both processes. */
export function speedOf(app: VoiceSpeed[]): string {
  // only the enhanced one's decode is cut short, before it has parts to tell
  return app.length === 0 ? '' :
    `${app[0].decode < 0 || app[0].parts.some((ms: number) => ms > 0) ? '增强包，每次 2.6 秒的音' : '基础包，每块 1.92 秒的音'} · CPU ${app[0].cpu}`;
}
