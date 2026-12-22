// 测速 in the App and, asked by a common event of this bundle's alone, in the keyboard: its answers come back through a
// file of the data group.
import { commonEventManager } from '@kit.BasicServicesKit';
import { fileIo as fs } from '@kit.CoreFileKit';
import { resourceManager } from '@kit.LocalizationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { VoiceSpeed, voiceSpeed } from 'libyoumo_ohos.so';
import { SPEED_RUNS, SpeedFile, speedRead, SpeedRun, speedRuns } from './VoiceSpeed';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const BUNDLE = 'io.github.sraw.youmo';
const SPEED_WANTED = `${BUNDLE}.VOICE_SPEED_WANTED`;
const FILE = 'voice-speed.txt';
const CLIP = 'voice/speed.wav';
const STEP_MS = 500;
// a keyboard up and listening answers at once; one still opening hears a later asking
const ASK_STEPS = 4;
const ANSWER_MS = 15000;
// the longest one run may take on a phone decoding some seconds a block
const COUNT_MS = 90000;
// an asking's data that stops the keyboard's 测速 after the run it is on: voice waits for it
export const SPEED_STOP = 'stop';

/** Each of SPEED_RUNS in turn, [each] told all so far; none more once [stopped]. */
export async function speedHere(resources: resourceManager.ResourceManager, root: string,
  each: (done: VoiceSpeed[]) => void, stopped: () => boolean = () => false): Promise<VoiceSpeed[]> {
  const bytes = resources.getRawFileContentSync(CLIP);
  const clip = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
  return speedRuns(async (r: SpeedRun) => {
    const s = await voiceSpeed(root, clip, r.threads, r.asked);
    hilog.info(DOMAIN, TAG, 'voice speed: %{public}s', JSON.stringify(s));
    return s;
  }, each, stopped);
}

/** The keyboard's for [run], asked again till it answers; [each] told all so far; rejected with what to tell the user. */
export async function speedOfKeyboard(root: string, run: string, gone: () => boolean,
  each: (done: VoiceSpeed[]) => void): Promise<void> {
  let count = -1;
  try {
    await askKeyboard(root, run, gone, each, (n: number) => {
      count = n;
    });
  } finally {
    // the page left or the keyboard too slow: what is left of it would keep voice from the user
    if (count !== SPEED_RUNS.length) {
      publish(SPEED_STOP);
    }
  }
}

function publish(data: string): void {
  commonEventManager.publish(SPEED_WANTED, { bundleName: BUNDLE, data: data }, (e) => {
    if (e) {
      hilog.warn(DOMAIN, TAG, 'speed wanted: %{public}d', e.code);
    }
  });
}

async function askKeyboard(root: string, run: string, gone: () => boolean, each: (done: VoiceSpeed[]) => void,
  counted: (n: number) => void): Promise<void> {
  let count = -1;
  let since = Date.now();
  for (let i = 0; !gone(); i++) {
    const read = readSpeed(root, run);
    if (read === undefined && i % ASK_STEPS === 0) {
      publish(run);
    }
    if (read !== undefined && read.done.length !== count) {
      count = read.done.length;
      counted(count);
      since = Date.now();
      each(read.done);
    }
    if (read !== undefined && read.failed.length > 0) {
      throw new Error(`键盘里没测成：${read.failed}`);
    }
    if (count === SPEED_RUNS.length) {
      return;
    }
    if (Date.now() - since > (count < 0 ? ANSWER_MS : COUNT_MS)) {
      throw new Error(count < 0 ? '键盘没有回应：先把幽默输入法设成当前键盘，再测一次' : '键盘测了很久没有测完');
    }
    await new Promise<void>((done: () => void) => {
      setTimeout(done, STEP_MS);
    });
  }
}

function readSpeed(root: string, run: string): SpeedFile | undefined {
  try {
    return speedRead(fs.readTextSync(`${root}/${FILE}`), run);
  } catch (e) {
    return undefined;
  }
}

/** The keyboard's side: its answer to [run] so far. */
export function tellSpeed(root: string, answer: SpeedFile): void {
  try {
    const f = fs.openSync(`${root}/${FILE}`, fs.OpenMode.CREATE | fs.OpenMode.WRITE_ONLY | fs.OpenMode.TRUNC);
    try {
      fs.writeSync(f.fd, JSON.stringify(answer));
    } finally {
      fs.closeSync(f);
    }
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'voice speed: %{public}s', (e as Error).message);
  }
}

/** The keyboard's side: [measure] called with each asking's number, the same one maybe again, or SPEED_STOP. */
export function onSpeedWanted(measure: (run: string) => void): void {
  commonEventManager.createSubscriber({ events: [SPEED_WANTED], publisherBundleName: BUNDLE })
    .then((s: commonEventManager.CommonEventSubscriber) => {
      subscriber = s;
      commonEventManager.subscribe(s, (e, data) => {
        if (!e && data.data !== undefined) {
          measure(data.data);
        }
      });
    })
    .catch((e: Error) => hilog.error(DOMAIN, TAG, 'speed wanted: %{public}s', e.message));
}

/** The keyboard's side, when it is gone: one made again subscribes anew. */
export function offSpeedWanted(): void {
  const s = subscriber;
  subscriber = undefined;
  if (s !== undefined) {
    commonEventManager.unsubscribe(s, (e) => {
      if (e) {
        hilog.warn(DOMAIN, TAG, 'speed wanted off: %{public}d', e.code);
      }
    });
  }
}

// gone, it would hear nothing more
let subscriber: commonEventManager.CommonEventSubscriber | undefined = undefined;
