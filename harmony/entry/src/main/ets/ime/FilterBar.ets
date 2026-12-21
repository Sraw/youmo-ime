// 展开候选's bar under the grid and the side keys (Android's ExpandedCandidateLayout.FilterBar): 调 or 笔 chosen is kept.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const PREFS = 'expanded_filter';
const KIND = 'expanded_filter_kind';
const STROKES = 'Stroke';
const TONES = 'Tone';

// read once: asked at every key and redraw, and written here alone. Also the choice for this run where a context has no
// preferences (the harness's application context has none)
let chosen: boolean | undefined = undefined;

/** 筛选方式: tones where 调 was chosen last (the bar's key, a two-finger swipe, the quick command), else strokes. */
export function tonesChosen(context: common.Context): boolean {
  if (chosen !== undefined) {
    return chosen;
  }
  let tones = false;
  try {
    tones = preferences.getPreferencesSync(context, { name: PREFS }).getSync(KIND, '') === TONES;
    chosen = tones;
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'filter kind: %{public}s', (e as Error).message);
  }
  return tones;
}

export function chooseTones(context: common.Context, tones: boolean): void {
  chosen = tones;
  try {
    const prefs = preferences.getPreferencesSync(context, { name: PREFS });
    prefs.putSync(KIND, tones ? TONES : STROKES);
    prefs.flush().catch((e: Error) => hilog.warn(DOMAIN, TAG, 'filter kind: %{public}s', e.message));
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'filter kind: %{public}s', (e as Error).message);
  }
}
