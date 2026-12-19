// 测速 in the App and, asked by a common event of this bundle's alone, in the keyboard: its answers come back through a
// file of the data group.
import { commonEventManager } from '@kit.BasicServicesKit';
import { fileIo as fs } from '@kit.CoreFileKit';
import { resourceManager } from '@kit.LocalizationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { VoiceSpeed, voiceSpeed } from 'libyoumo_ohos.so';
import { SPEED_RUNS, SpeedFile, speedRead, SpeedWait } from './VoiceSpeed';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const BUNDLE = 'io.github.sraw.youmo';
const SPEED_WANTED = `${BUNDLE}.VOICE_SPEED_WANTED`;
const FILE = 'voice-speed.txt';
const CLIP = 'voice/speed.wav';
const STEP_MS = 500;
const ASK_STEPS = 4;

/** Each of SPEED_RUNS in turn while it [goesOn], [each] told all so far. */
export async function speedHere(resources: resourceManager.ResourceManager, root: string, goesOn: () => boolean,
  each: (done: VoiceSpeed[]) => void): Promise<void> {
  const bytes = resources.getRawFileContentSync(CLIP);
  const clip = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
  let done: VoiceSpeed[] = [];
  for (const r of SPEED_RUNS) {
    if (!goesOn()) {
      return;
    }
    let s: VoiceSpeed;
    try {
      s = await voiceSpeed(root, clip, r.threads, r.asked);
    } catch (e) {
      // stopped, as whoever did knows
      if (!goesOn()) {
        return;
      }
      throw new Error((e as Error).message);
    }
    hilog.info(DOMAIN, TAG, 'voice speed: %{public}s', JSON.stringify(s));
    done = done.concat([s]);
    each(done);
  }
}

/** The keyboard's for [run], asked all the while, as it stops once the App is silent: [each] told what the page is to
 *  say and all so far; the answer why it ended short of all, '' if it did not. */
export async function speedOfKeyboard(root: string, run: string, gone: () => boolean,
  each: (said: string, done: VoiceSpeed[]) => void): Promise<string> {
  const wait = new SpeedWait(Date.now());
  for (let i = 0; !gone(); i++) {
    if (i % ASK_STEPS === 0) {
      askSpeed(run);
    }
    const read = readSpeed(root, run);
    const over = wait.look(read, Date.now());
    if (read !== undefined) {
      each(wait.said, read.done);
    }
    if (over) {
      return wait.stopped;
    }
    await new Promise<void>((done: () => void) => {
      setTimeout(done, STEP_MS);
    });
  }
  return '';
}

/** The App asks the keyboard for [run]; '' : for none, what it measures stopped and the models of its last talk let go. */
export function askSpeed(run: string): void {
  commonEventManager.publish(SPEED_WANTED, { bundleName: BUNDLE, data: run }, (e) => {
    if (e) {
      hilog.warn(DOMAIN, TAG, 'speed wanted: %{public}d', e.code);
    }
  });
}

function readSpeed(root: string, run: string): SpeedFile | undefined {
  try {
    return speedRead(fs.readTextSync(`${root}/${FILE}`), run);
  } catch (e) {
    return undefined;
  }
}

/** The keyboard's side: its answer so far. */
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

/** The keyboard's side: [asked] called with each asking's number, the same one again and again, till the answer is
 *  called: a keyboard may begin before the one it replaces is gone, so each has its own. */
export function onSpeedWanted(asked: (run: string) => void): () => void {
  // kept by the answer, as gone it would hear nothing more
  let subscriber: commonEventManager.CommonEventSubscriber | undefined = undefined;
  let over = false;
  commonEventManager.createSubscriber({ events: [SPEED_WANTED], publisherBundleName: BUNDLE })
    .then((s: commonEventManager.CommonEventSubscriber) => {
      if (over) {
        return;
      }
      subscriber = s;
      commonEventManager.subscribe(s, (e, data) => {
        if (!e && !over) {
          asked(data.data ?? '');
        }
      });
    })
    .catch((e: Error) => hilog.error(DOMAIN, TAG, 'speed wanted: %{public}s', e.message));
  return () => {
    over = true;
    if (subscriber !== undefined) {
      commonEventManager.unsubscribe(subscriber);
      subscriber = undefined;
    }
  };
}
