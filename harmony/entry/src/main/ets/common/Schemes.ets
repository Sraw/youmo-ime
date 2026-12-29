// The user's 双拼 schemes as this side reads them: the files are the keyboard's own (`shuangpin` beside its learning), and
// what they say is the engine's library's (scheme_page).
import { hilog } from '@kit.PerformanceAnalysisKit';
import { boardFallback, readLayout, schemeDelete, SchemeInUse, schemeInUse, SchemeKept, schemeName, SchemeRow, schemeRows } from 'libyoumo_ohos.so';
import { optionIn, SEMICOLON_SCHEMES, SHUANGPIN_SCHEME } from './InputMethods';
import { afterScheme, CUSTOM, keyboardPuts, layoutsIn, LayoutWrite } from './Layouts';
import { Settings, SettingsStore } from './Settings';

const DOMAIN = 0x5970;
const TAG = 'youmo';

/** The scheme typed with where [stored] is chosen, its file read so that the library's boards know it. */
export function schemeRead(store: SettingsStore | undefined, stored: string): SchemeInUse {
  const own = SHUANGPIN_SCHEME.values.indexOf(stored) < 0;
  const dir = own ? store?.foundPath('engine') : '';
  if (dir !== undefined) {
    try {
      const now = schemeInUse(dir, stored);
      if (own) {
        if (now.stored === stored && now.semicolon) {
          SEMICOLON_SCHEMES.add(stored);
        } else {
          SEMICOLON_SCHEMES.delete(stored);
        }
      }
      return now;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'scheme: %{public}s', (e as Error).message);
    }
  }
  const xiaohe = SHUANGPIN_SCHEME.values[0];
  return { stored: xiaohe, scheme: xiaohe, semicolon: false };
}

/** The app's own, then the user's; the app's alone where the directory is not found yet. */
export function schemesOf(store: SettingsStore | undefined, stored: string): SchemeRow[] {
  const dir = store?.foundPath('engine');
  return dir === undefined ? schemeRows('', SHUANGPIN_SCHEME.values[0]) : schemeRows(dir, stored);
}

export function schemeCalled(store: SettingsStore | undefined, stored: string): string {
  const dir = store?.foundPath('engine');
  try {
    return dir === undefined ? '' : schemeName(dir, stored);
  } catch (e) {
    hilog.error(DOMAIN, TAG, 'scheme: %{public}s', (e as Error).message);
    return '';
  }
}

/** [r] deleted, 小鹤 put in the setting by [use] first where it is in use: a ready-made one still chosen, the rows add again. */
export function schemeRemoved(dir: string, r: SchemeRow, use: (stored: string) => void): SchemeKept {
  if (r.inUse) {
    use(SHUANGPIN_SCHEME.values[0]);
  }
  return schemeDelete(dir, r.stored);
}

/** Once a scheme is chosen or its keys changed: what it does not offer is stored as the keyboard drawn for it, as Android does. */
export function schemeChosen(store: SettingsStore | undefined, s: Settings): LayoutWrite[] {
  schemeRead(store, optionIn(s.options, SHUANGPIN_SCHEME));
  const back = s.shuangpinKeyboard === CUSTOM ? null : boardFallback(s.shuangpinKeyboard, s.scheme);
  if (back !== null || store === undefined) {
    return back === null ? [] : keyboardPuts('shuangpin', back, '');
  }
  try {
    return afterScheme(s, layoutsIn(store.dataFiles, readLayout));
  } catch (e) {
    // not listed now: the user's stays chosen
    hilog.warn(DOMAIN, TAG, 'layouts: %{public}s', (e as Error).message);
    return [];
  }
}
