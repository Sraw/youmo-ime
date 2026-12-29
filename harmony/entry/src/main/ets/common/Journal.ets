// The log and the field inspector of 开发者 (Android's LogActivity and EditorInfoWindow). The log is Rust's
// (journal.rs): HarmonyOS lets no app read hilog back. The field's description goes by a file, as the page is the app's and
// the field the keyboard's.
import { inputMethodEngine } from '@kit.IMEKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { journalNote, journalOpen } from 'libyoumo_ohos.so';
import { FIELD_INFO, fieldLines, fieldNumbers } from './FieldInfo';
import { FIELD_INSPECTOR, Settings, SettingsStore } from './Settings';

// the directory and 详细记录日志 the log was last opened with
let opened: string = '';
// the last field noted, and when: the system starts one twice within a moment
let noted: string = '';
let notedAt: number = 0;
const SAME_MS = 500;

/** This process's log kept from now on, again where 详细记录日志 changed. */
export function openJournal(store: SettingsStore, keyboard: boolean, s: Settings = store.read()): void {
  const dir = store.foundPath('.');
  if (dir !== undefined && opened !== `${s.verboseLog} ${dir}`) {
    opened = `${s.verboseLog} ${dir}`;
    journalOpen(dir, keyboard, s.verboseLog);
  }
}

/**
 * A field starts: noted by its numbers alone, and described for the inspector where that is on, a [password]'s never.
 * Nothing it meets stops the field's start.
 */
export function noteField(store: SettingsStore | undefined, s: Settings, a: inputMethodEngine.EditorAttribute | undefined,
  password: boolean): void {
  try {
    if (store === undefined || a === undefined || store.foundPath('.') === undefined) {
      return;
    }
    openJournal(store, true, s);
    const numbers = fieldNumbers(a);
    const now = Date.now();
    if (numbers !== noted || now - notedAt > SAME_MS) {
      journalNote('field', numbers);
    }
    noted = numbers;
    notedAt = now;
    // [s] may be from before the switch was turned off
    if (!password && s.fieldInspector && store.read().fieldInspector) {
      store.dataFiles.write(FIELD_INFO, JSON.stringify(fieldLines(a)));
    }
  } catch (e) {
    hilog.warn(0x5970, 'youmo', 'field note: %{public}s', (e as Error).message);
  }
}

/** 编辑器信息检查器 set by the app; off, what it described goes once that is saved. */
export function putInspector(store: SettingsStore, on: boolean): Promise<void> {
  return store.put(FIELD_INSPECTOR, on).then(() => dropFieldInfo(store));
}

/** What the inspector left while it is off: the keyboard may have been writing as it was turned off. */
export function dropFieldInfo(store: SettingsStore): void {
  try {
    const s = store.read();
    if (store.foundPath('.') !== undefined && s.appOk && !s.fieldInspector) {
      store.dataFiles.remove(FIELD_INFO);
      store.dataFiles.remove(`${FIELD_INFO}.tmp`);
    }
  } catch (e) {
    hilog.warn(0x5970, 'youmo', 'field info: %{public}s', (e as Error).message);
  }
}
