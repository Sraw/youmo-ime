// The settings' preference files in memory, each test's own: the test process's context opens no preferences (IME
// Kit's stage-only calls refuse it), and the app's real files are not a test's to change.
import { preferences } from '@kit.ArkData';
import { IME_FILE, WRITTEN } from '../../../main/ets/common/Settings';
import { Getter, GROUP, PrefsFiles } from '../../../main/ets/common/SettingsFiles';

// the app's settings file, as the app first writes it (its name is Settings.ets's own)
const APP_FILE = 'settings';
// preferences' answer where the profile has no data group, as an unsigned HAP on the emulator
const NO_GROUP = 15501002;

class NoGroup extends Error {
  readonly code: number = NO_GROUP;

  constructor() {
    super('Invalid dataGroupId.');
  }
}

export class MemoryPrefs implements PrefsFiles {
  private readonly files: Map<string, Map<string, preferences.ValueType>> = new Map();

  private readonly grouped: boolean;

  // the process's own files, no data group (the settings in the app's sandbox, as an unsigned HAP's) unless [grouped]; both
  // written, as after the app's first start: the keyboard takes an unwritten one as not read yet
  constructor(grouped: boolean = false) {
    this.grouped = grouped;
    [APP_FILE, IME_FILE].forEach((file: string) => this.fileOf(file, grouped ? GROUP : undefined).set(WRITTEN, true));
  }

  private fileOf(file: string, group: string | undefined): Map<string, preferences.ValueType> {
    if (group === GROUP && !this.grouped) {
      throw new NoGroup();
    }
    const id = `${group ?? ''}/${file}`;
    let keys = this.files.get(id);
    if (keys === undefined) {
      keys = new Map<string, preferences.ValueType>();
      this.files.set(id, keys);
    }
    return keys;
  }

  getter(file: string, group: string | undefined, _fresh: boolean): Getter {
    const keys = this.fileOf(file, group);
    return (key: string, fallback: preferences.ValueType) => keys.get(key) ?? fallback;
  }

  put(file: string, group: string | undefined, key: string, value: preferences.ValueType): Promise<void> {
    this.fileOf(file, group).set(key, value);
    return Promise.resolve();
  }

  all(file: string, group: string | undefined): Map<string, preferences.ValueType> {
    return new Map<string, preferences.ValueType>(this.fileOf(file, group));
  }

  change(file: string, group: string | undefined, puts: [string, preferences.ValueType][], removes: string[]): Promise<void> {
    const keys = this.fileOf(file, group);
    removes.forEach((key: string) => keys.delete(key));
    puts.forEach((p: [string, preferences.ValueType]) => keys.set(p[0], p[1]));
    return Promise.resolve();
  }
}
