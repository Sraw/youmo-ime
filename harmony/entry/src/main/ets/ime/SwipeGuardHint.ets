// How many times the typing guard's notice was said, kept in the app's own preferences.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const PREFS = 'swipe_guard';
const SHOWN = 'swipe_guard_hint_shown';
const TIMES = 3;

/** 「打字时这个滑动不触发…」 the first three times a swipe is guarded; counted on this device alone, as the settings' schema has it. */
export function swipeGuardHintDue(context: common.Context): boolean {
  try {
    const prefs = preferences.getPreferencesSync(context, { name: PREFS });
    const shown = prefs.getSync(SHOWN, 0) as number;
    if (shown >= TIMES) {
      return false;
    }
    prefs.putSync(SHOWN, shown + 1);
    prefs.flush().catch((e: Error) => hilog.warn(DOMAIN, TAG, 'hint: %{public}s', e.message));
    return true;
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'hint: %{public}s', (e as Error).message);
    return false;
  }
}
