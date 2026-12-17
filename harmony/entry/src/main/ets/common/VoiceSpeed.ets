// 测速's answers as the voice settings page shows them: the same work in the App and in the keyboard side by side, one
// screenshot telling a slow phone from a slow keyboard.
import type { VoiceSpeed } from 'libyoumo_ohos.so';

export const SPEED_THREADS: number[] = [1, 2, 3, 4];

/** What the keyboard has measured of the App's asking numbered run, in the data group; failed: why it stopped. */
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
  return v < 0 ? '读不到' : `${Math.round(v * 100)}`;
}

/** A row's name, then a cell per count of threads, empty where not measured yet. */
export function speedRows(app: VoiceSpeed[], keyboard: VoiceSpeed[]): string[][] {
  const row = (name: string, of: VoiceSpeed[], cell: (s: VoiceSpeed) => string): string[] =>
    [name].concat(SPEED_THREADS.map((n: number) => {
      const s = of.find((s: VoiceSpeed) => s.threads === n);
      return s === undefined ? '' : cell(s);
    }));
  const decode = (s: VoiceSpeed): string => `${Math.round(s.decode)}`;
  const clock = (s: VoiceSpeed): string => `${Math.round(s.mhz)}`;
  return [
    ['线程数'].concat(SPEED_THREADS.map((n: number) => `${n}`)),
    row('解码 毫秒 · App', app, decode),
    row('解码 毫秒 · 键盘', keyboard, decode),
    row('空转 MHz · App', app, clock),
    row('空转 MHz · 键盘', keyboard, clock),
    row('空转占核 % · App', app, (s: VoiceSpeed) => share(s.share)),
    row('空转占核 % · 键盘', keyboard, (s: VoiceSpeed) => share(s.share))
  ];
}

/** What the rows leave out of one process's, empty before its three threads are measured. */
export function speedSaid(name: string, of: VoiceSpeed[]): string {
  const one = of.find((s: VoiceSpeed) => s.threads === 1);
  // a talk's own count
  const three = of.find((s: VoiceSpeed) => s.threads === 3);
  if (one === undefined || three === undefined) {
    return '';
  }
  const cpu = three.own < 0 ? 'CPU 时间读不到' : `主线程占 CPU ${share(three.own)}%、帮手共 ${three.others.toFixed(1)} 个核`;
  return `${name}：装模型 ${(three.load / 1000).toFixed(1)} s · 读内存 ${one.memory.toFixed(1)} GB/s · 3 线程解码时${cpu}`;
}
