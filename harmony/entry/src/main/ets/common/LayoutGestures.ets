// What 0.8.0 took from the user's layouts' files for a key's long press and swipes, made the user's settings once
// (file_gestures.rs): the app stores it, the keyboard till then reads it so.
import { preferences } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { LayoutGestures, layoutGestures } from 'libyoumo_ohos.so';
import { layoutOf, SLOTS } from './Layouts';
import { committed } from './RestoreFiles';
import { KEY_LISTS, KEY_SWIPES, Settings, SettingsStore } from './Settings';

const DOMAIN = 0x5970;
const TAG = 'youmo';

// what the keyboard's last move was of and came to: until the app is opened it asks at every field, of the same texts.
// The files change only by the app, which stores the move; one that came to nothing is asked again.
let last: string = '';
let came: LayoutGestures | null = null;

function usedBy(s: Settings): string[] {
  return SLOTS.map((slot: string) => layoutOf(s, slot)).concat([s.numberLayout, s.symbolsLayout]);
}

function moved(store: SettingsStore, s: Settings): LayoutGestures | null {
  // the files not found yet are not files without any
  if (!store.dataReady || !s.appOk || s.keySwipesUnread) {
    return null;
  }
  try {
    const used = usedBy(s);
    return layoutGestures(store.dataFiles.home(), used, s.keyLists ?? '', s.keySwipes);
  } catch (e) {
    hilog.error(DOMAIN, TAG, 'layout gestures: %{public}s', (e as Error).message);
    return null;
  }
}

/** [s] with them, for the keyboard; nothing stored. */
export function withLayoutGestures(store: SettingsStore, s: Settings): Settings {
  const of = JSON.stringify([usedBy(s), s.keyLists ?? '', s.keySwipes]);
  if (came === null || of !== last) {
    came = moved(store, s);
    last = of;
  }
  const now = came;
  if (now !== null) {
    s.keyLists = now.lists;
    s.keySwipes = now.swipes;
  }
  return s;
}

/** Stored, both in one flush; the store reads them at once. Before a page of the app changes a key or a layout. */
export function keepLayoutGestures(store: SettingsStore): void {
  // a restore half done may have put its settings and not its layouts yet
  const now = store.dataReady && committed(store.dataFiles.home()) ? null : moved(store, store.read());
  if (now !== null) {
    const puts: [string, preferences.ValueType][] = [[KEY_LISTS, now.lists], [KEY_SWIPES, now.swipes]];
    store.change(puts, []).catch((e: Error) => hilog.error(DOMAIN, TAG, 'layout gestures: %{public}s', e.message));
  }
}
