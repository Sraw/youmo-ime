// The app asking the keyboard, another process, to let go of the learning: told by a common event of this bundle's alone.
import { commonEventManager } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { LearningHold, learningFree } from 'libyoumo_ohos.so';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const BUNDLE = 'io.github.sraw.youmo';
const STORE_WANTED = `${BUNDLE}.STORE_WANTED`;
const WAIT_MS = 5000;
const STEP_MS = 100;
// asked again: a field may have opened an engine since
const ASK_STEPS = 10;

// whether no engine is on the learning in [dir], the keyboard asked to close its own
export async function storeFree(dir: string): Promise<boolean> {
  for (let i = 0; i * STEP_MS < WAIT_MS; i++) {
    if (learningFree(dir)) {
      return true;
    }
    if (i % ASK_STEPS === 0) {
      commonEventManager.publish(STORE_WANTED, { bundleName: BUNDLE }, (e) => {
        if (e) {
          hilog.warn(DOMAIN, TAG, 'store wanted: %{public}d', e.code);
        }
      });
    }
    await new Promise<void>((done: () => void) => {
      setTimeout(done, STEP_MS);
    });
  }
  return learningFree(dir);
}

// the learning's lock for a restore's files; undefined where the keyboard does not let go of it
export async function holdStore(dir: string): Promise<LearningHold | undefined> {
  if (!await storeFree(dir)) {
    return undefined;
  }
  const hold = new LearningHold(dir);
  return hold.held ? hold : undefined;
}

// the keyboard's side
export function onStoreWanted(letGo: () => void): void {
  commonEventManager.createSubscriber({ events: [STORE_WANTED], publisherBundleName: BUNDLE })
    .then((s: commonEventManager.CommonEventSubscriber) => {
      subscriber = s;
      commonEventManager.subscribe(s, (e) => {
        if (!e) {
          letGo();
        }
      });
    })
    .catch((e: Error) => hilog.error(DOMAIN, TAG, 'store wanted: %{public}s', e.message));
}

// gone, it would hear nothing more
let subscriber: commonEventManager.CommonEventSubscriber | undefined = undefined;
