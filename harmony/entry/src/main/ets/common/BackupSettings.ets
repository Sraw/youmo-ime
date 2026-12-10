// The settings and input methods a backup carries, out of the app's preferences and back into them. Android's PhoneSettings.
// What is read for an undo carries besides the preferences as they were.
import type { BackupLocal, CarriedSetting } from 'libyoumo_ohos.so';
import { preferences } from '@kit.ArkData';
import { ENABLED_METHODS, INPUT_METHODS, methodsOf } from './InputMethods';
import { FUZZY, FUZZY_PAIRS, fuzzyOf } from './Settings';

const FUZZY_PATH = 'Fuzzy/';

interface SettingsJson {
  v: number;
  values: Record<string, Object>;
  // an undo's: each preference there was; another of these settings is taken away
  prefs?: Record<string, Object>;
}

interface MethodsJson {
  v: number;
  enabled: string[];
  offered: string[];
  // an undo's: the preference as it was, null for none
  pref?: string | null;
}

export class PrefsChange {
  readonly puts: [string, preferences.ValueType][] = [];
  readonly removes: string[] = [];
}

function prefOf(c: CarriedSetting): string {
  // Fuzzy/NG_GN is 纠正错拼和按偏的键, an option of its own, not one of FUZZY's pairs
  return !c.engine ? c.key : FUZZY_PAIRS.some((p: string[]) => c.key === FUZZY_PATH + p[0]) ? FUZZY : `engine/${c.key}`;
}

function textOf(app: Map<string, preferences.ValueType>, key: string): string {
  const v = app.get(key);
  return typeof v === 'string' ? v : '';
}

// what is stored under another type than its own is left out, so the backup has the default
function valueOf(c: CarriedSetting, v: preferences.ValueType | undefined): Object | undefined {
  if (v === undefined) {
    return undefined;
  }
  if (c.engine) {
    return c.kind === 'bool' ? v === 'True' : c.kind === 'number' ? Number(v) : String(v);
  }
  const type = c.kind === 'text' ? 'string' : c.kind === 'bool' ? 'boolean' : 'number';
  return typeof v === type ? v as Object : undefined;
}

export function localOf(app: Map<string, preferences.ValueType>, carried: CarriedSetting[]): BackupLocal {
  const settings: SettingsJson = { v: 1, values: {}, prefs: {} };
  const fuzzy = fuzzyOf(textOf(app, FUZZY));
  carried.forEach((c: CarriedSetting) => {
    const pref = prefOf(c);
    const stored = app.get(pref);
    if (stored !== undefined && settings.prefs !== undefined) {
      settings.prefs[pref] = stored as Object;
    }
    const value = pref === FUZZY ? fuzzy.includes(c.key.substring(FUZZY_PATH.length)) : valueOf(c, stored);
    if (value !== undefined) {
      settings.values[c.key] = value;
    }
  });
  const methods: MethodsJson = {
    v: 1, enabled: methodsOf(textOf(app, ENABLED_METHODS)), offered: INPUT_METHODS.map((m: string[]) => m[0]),
    pref: app.has(ENABLED_METHODS) ? textOf(app, ENABLED_METHODS) : null
  };
  return { settingsJson: JSON.stringify(settings), inputMethodsJson: JSON.stringify(methods) };
}

export function settingsChange(json: string, app: Map<string, preferences.ValueType>, carried: CarriedSetting[]): PrefsChange {
  const root = JSON.parse(json) as SettingsJson;
  const out = new PrefsChange();
  const before = root.prefs;
  if (before !== undefined) {
    new Set<string>(carried.map((c: CarriedSetting) => prefOf(c))).forEach((pref: string) => {
      const was = before[pref] as Object | undefined;
      if (was !== undefined) {
        out.puts.push([pref, was as preferences.ValueType]);
      } else if (app.has(pref)) {
        out.removes.push(pref);
      }
    });
    return out;
  }
  let fuzzy = fuzzyOf(textOf(app, FUZZY));
  let pairs = false;
  carried.forEach((c: CarriedSetting) => {
    const v = root.values[c.key] as Object | undefined;
    const pref = prefOf(c);
    if (v === undefined) {
      return;
    }
    if (pref === FUZZY) {
      const pair = c.key.substring(FUZZY_PATH.length);
      fuzzy = fuzzy.filter((f: string) => f !== pair).concat(v === true ? [pair] : []);
      pairs = true;
    } else {
      out.puts.push([pref, !c.engine ? v as preferences.ValueType : v === true ? 'True' : v === false ? 'False' : String(v)]);
    }
  });
  if (pairs) {
    out.puts.push([FUZZY, JSON.stringify(FUZZY_PAIRS.map((p: string[]) => p[0]).filter((p: string) => fuzzy.includes(p)))]);
  }
  return out;
}

export function methodsChange(json: string): PrefsChange {
  const root = JSON.parse(json) as MethodsJson;
  const out = new PrefsChange();
  if (root.pref === null) {
    out.removes.push(ENABLED_METHODS);
  } else {
    out.puts.push([ENABLED_METHODS, root.pref ?? JSON.stringify(root.enabled)]);
  }
  return out;
}
