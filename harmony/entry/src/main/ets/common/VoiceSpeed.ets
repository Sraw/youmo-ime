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

/** What the keyboard has measured of the App's asking numbered run, in the data group; failed: why it stopped. */
/** Each of SPEED_RUNS in turn through [one], [each] told all so far; none more once [stopped]. */
export async function speedRuns<T>(one: (r: SpeedRun) => Promise<T>, each: (done: T[]) => void,
  stopped: () => boolean): Promise<T[]> {
  let done: T[] = [];
  for (const r of SPEED_RUNS) {
    if (stopped()) {
      break;
    }
    done = done.concat([await one(r)]);
    each(done);
  }
  return done;
}

export interface SpeedFile {
  run: string;
  done: VoiceSpeed[];
  failed: string;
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

function share(v: number): string {
  return v < 0 ? '读不到' : `${Math.round(v * 100)}%`;
}

function of(done: VoiceSpeed[], r: SpeedRun): VoiceSpeed | undefined {
  return done.find((s: VoiceSpeed) => s.threads === r.threads && s.asked === r.asked);
}

/** A row's name, then a cell per run, empty where not measured yet; 优: the helpers of the first one's priority. */
export function speedRows(app: VoiceSpeed[], keyboard: VoiceSpeed[]): string[][] {
  const two = (name: string, cell: (s: VoiceSpeed) => number, digits: number = 0): string[][] => {
    const row = (where: string, done: VoiceSpeed[]): string[] =>
      [`${name} · ${where}`].concat(SPEED_RUNS.map((r: SpeedRun) => {
        const s = of(done, r);
        return s === undefined ? '' : cell(s).toFixed(digits);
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
  return app.length === 0 ? '' :
    `${app[0].parts.some((ms: number) => ms > 0) ? '增强包，每次 2.6 秒的音' : '基础包，每块 1.92 秒的音'} · CPU ${app[0].cpu}`;
}
