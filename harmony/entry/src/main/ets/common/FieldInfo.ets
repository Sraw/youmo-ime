// What an app says of a field, for the inspector page and the log. Apart from Journal.ets so it loads where the engine's
// library does not (unit tests).
import { inputMethodEngine } from '@kit.IMEKit';

export const FIELD_INFO = 'field-info.json';

// the SDK names them and says no numbers: OpenHarmony's TextInputType and EnterKeyType
const PATTERNS: Map<number, string> = new Map([[-1, 'NULL'], [0, 'TEXT'], [1, 'MULTILINE'], [2, 'NUMBER'], [3, 'PHONE'], [4, 'DATETIME'], [5, 'EMAIL'],
  [6, 'URI'], [7, 'PASSWORD'], [8, 'PASSWORD_NUMBER'], [9, 'PASSWORD_SCREEN_LOCK'], [10, 'USER_NAME'], [11, 'NEW_PASSWORD'],
  [12, 'NUMBER_DECIMAL'], [13, 'ONE_TIME_CODE']]);
const ENTERS: string[] = ['UNSPECIFIED', 'NONE', 'GO', 'SEARCH', 'SEND', 'NEXT', 'DONE', 'PREVIOUS', 'NEWLINE'];

function named(name: string | undefined, n: number): string {
  return name === undefined ? `${n}` : `${name} (${n})`;
}

/** Each of [a]'s attributes, its name and value as the inspector shows them. */
export function fieldLines(a: inputMethodEngine.EditorAttribute): string[][] {
  return [['bundleName', a.bundleName ?? ''], ['abilityName', a.abilityName ?? ''],
    ['inputPattern', named(PATTERNS.get(a.inputPattern), a.inputPattern)],
    ['enterKeyType', named(ENTERS[a.enterKeyType], a.enterKeyType)], ['isTextPreviewSupported', `${a.isTextPreviewSupported}`],
    ['capitalizeMode', `${a.capitalizeMode ?? ''}`], ['immersiveMode', `${a.immersiveMode ?? ''}`],
    ['gradientMode', `${a.gradientMode ?? ''}`], ['consumeKeyEvents', `${a.consumeKeyEvents ?? ''}`],
    ['windowId', `${a.windowId ?? ''}`], ['displayId', `${a.displayId ?? ''}`], ['placeholder', a.placeholder ?? '']];
}

/** What the log has of it: no name or text of the app's, which would say where the user types. */
export function fieldNumbers(a: inputMethodEngine.EditorAttribute): string {
  return `pattern=${a.inputPattern} enter=${a.enterKeyType} preview=${a.isTextPreviewSupported} caps=${a.capitalizeMode ?? -1}`;
}

/** [fieldLines] as the keyboard wrote them; none for a file that does not read. */
export function fieldLinesOf(json: string): string[][] {
  try {
    const lines = JSON.parse(json) as string[][];
    return Array.isArray(lines) ? lines.filter((l: string[]) => Array.isArray(l) && l.length === 2) : [];
  } catch (e) {
    return [];
  }
}
