import { hilog } from '@kit.PerformanceAnalysisKit';
import { boardShown, readLayout } from 'libyoumo_ohos.so';
import { PINYIN } from './InputMethods';
import { ChosenLayouts, FULL } from './Layouts';
import { Settings, SettingsStore } from './Settings';

/** Pinyin's keyboard now as boardShown names it, a layout of the user's by what it stands on. */
export function pinyinLayout(store: SettingsStore, s: Settings): string {
  const chosen = new ChosenLayouts(readLayout);
  try {
    chosen.choose(s, s.layoutsGen, store.dataFiles);
  } catch (e) {
    hilog.warn(0x5970, 'youmo', 'guide: layouts: %{public}s', (e as Error).message);
  }
  return boardShown(PINYIN, chosen.pinyinKeyboard, chosen.shuangpinKeyboard, chosen.englishKeyboard, FULL, s.scheme, false);
}
