// 展开候选's bar under the grid and the side keys (Android's ExpandedCandidateLayout.FilterBar): 调 or 笔 chosen is kept.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const PREFS = 'expanded_filter';
const KIND = 'expanded_filter_kind';
const STROKES = 'Stroke';

/** Whether the bar shows tones beside its 调/笔 key, strokes when 笔 was chosen last. */
export function tonesChosen(context: common.Context): boolean {
  try {
    return preferences.getPreferencesSync(context, { name: PREFS }).getSync(KIND, '') !== STROKES;
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'filter kind: %{public}s', (e as Error).message);
    return true;
  }
}

export function chooseTones(context: common.Context, tones: boolean): void {
  try {
    const prefs = preferences.getPreferencesSync(context, { name: PREFS });
    prefs.putSync(KIND, tones ? 'Tone' : STROKES);
    prefs.flush().catch((e: Error) => hilog.warn(DOMAIN, TAG, 'filter kind: %{public}s', e.message));
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'filter kind: %{public}s', (e as Error).message);
  }
}
