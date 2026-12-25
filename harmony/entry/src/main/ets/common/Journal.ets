// The log and the field inspector of 开发者 (Android's LogActivity and EditorInfoWindow). The log is Rust's
// (journal.rs): HarmonyOS lets no app read hilog back. The field's description goes by a file, as the page is the app's and
// the field the keyboard's.
import { inputMethodEngine } from '@kit.IMEKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { journalNote, journalOpen } from 'libyoumo_ohos.so';
import { FIELD_INFO, fieldLines, fieldNumbers } from './FieldInfo';
import { Settings, SettingsStore } from './Settings';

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

/** A field starts: noted by its numbers alone, and described for the inspector where that is on. */
export function noteField(store: SettingsStore | undefined, s: Settings, a: inputMethodEngine.EditorAttribute | undefined): void {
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
  if (!s.fieldInspector) {
    return;
  }
  try {
    store.dataFiles.write(FIELD_INFO, JSON.stringify(fieldLines(a)));
  } catch (e) {
    hilog.warn(0x5970, 'youmo', 'field info: %{public}s', (e as Error).message);
  }
}
