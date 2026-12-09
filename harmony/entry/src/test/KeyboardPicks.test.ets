import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { appPuts, chosen, KEYBOARDS_GEN, KEYBOARDS_SEEN, pickPuts, pickRemoves, withPicks } from '../main/ets/common/KeyboardPicks';
import { ENGLISH_KEYBOARD, PINYIN_KEYBOARD, PINYIN_LAYOUT } from '../main/ets/common/Layouts';

type Get = (key: string, fallback: preferences.ValueType) => preferences.ValueType;
type Put = [string, preferences.ValueType];

class File {
  readonly values: Map<string, preferences.ValueType> = new Map();
  readonly get: Get = (key: string, fallback: preferences.ValueType) => this.values.get(key) ?? fallback;

  change(puts: Put[], removes: string[] = []): void {
    puts.forEach((p: Put) => this.values.set(p[0], p[1]));
    removes.forEach((k: string) => this.values.delete(k));
  }
}

function keyboardPicks(app: File, ime: File, puts: Put[]): void {
  ime.change(pickPuts(app.get, puts), pickRemoves(app.get, ime.get, puts));
}

function appWrites(app: File, ime: File, puts: Put[]): void {
  app.change(puts.concat(appPuts(app.get, ime.get, puts.map((p: Put) => p[0]))));
}

export default function keyboardPicksTest() {
  describe('KeyboardPicks', () => {
    it('the_keyboards_pick_stands_until_the_app_writes_one_of_these_keys', 0, () => {
      const app = new File();
      const ime = new File();
      app.change([[PINYIN_KEYBOARD, 'Full'], [ENGLISH_KEYBOARD, 'Full']]);
      keyboardPicks(app, ime, [[PINYIN_KEYBOARD, 'Keys18']]);
      expect(chosen(app.get, ime.get)(PINYIN_KEYBOARD, '')).assertEqual('Keys18');
      // another key of the app's leaves it
      appWrites(app, ime, [['haptic', 'Enabled']]);
      expect(chosen(app.get, ime.get)(PINYIN_KEYBOARD, '')).assertEqual('Keys18');
      // the app's page writes English's: the keyboard's pinyin goes into the app's file first
      appWrites(app, ime, [[ENGLISH_KEYBOARD, 'NineKeys']]);
      expect(app.values.get(PINYIN_KEYBOARD)).assertEqual('Keys18');
      expect(chosen(app.get, ime.get)(ENGLISH_KEYBOARD, '')).assertEqual('NineKeys');
      // then pinyin's: the app's wins over the keyboard's older pick
      appWrites(app, ime, [[PINYIN_KEYBOARD, 'NineKeys']]);
      expect(chosen(app.get, ime.get)(PINYIN_KEYBOARD, '')).assertEqual('NineKeys');
      expect(app.values.get(KEYBOARDS_GEN) as number > 0).assertTrue();
    });

    it('a_pick_after_the_app_wrote_drops_the_keyboards_older_ones', 0, () => {
      const app = new File();
      const ime = new File();
      keyboardPicks(app, ime, [[PINYIN_LAYOUT, 'mine'], [PINYIN_KEYBOARD, 'Custom']]);
      appWrites(app, ime, [[PINYIN_KEYBOARD, 'Keys14'], [PINYIN_LAYOUT, '']]);
      keyboardPicks(app, ime, [[ENGLISH_KEYBOARD, 'NineKeys']]);
      expect(ime.values.has(PINYIN_LAYOUT)).assertFalse();
      expect(ime.values.get(KEYBOARDS_SEEN)).assertEqual(app.values.get(KEYBOARDS_GEN));
      const keys = chosen(app.get, ime.get);
      expect(keys(PINYIN_KEYBOARD, '')).assertEqual('Keys14');
      expect(keys(ENGLISH_KEYBOARD, '')).assertEqual('NineKeys');
    });

    it('a_backup_has_the_picks_that_stand', 0, () => {
      const app = new File();
      const ime = new File();
      app.change([[PINYIN_KEYBOARD, 'Full']]);
      keyboardPicks(app, ime, [[PINYIN_KEYBOARD, 'Keys18']]);
      const all = new Map<string, preferences.ValueType>(app.values);
      withPicks(all, ime.get);
      expect(all.get(PINYIN_KEYBOARD)).assertEqual('Keys18');
      // a restore writes the key: its value is the one that stands
      appWrites(app, ime, [[PINYIN_KEYBOARD, 'Keys14']]);
      const after = new Map<string, preferences.ValueType>(app.values);
      withPicks(after, ime.get);
      expect(after.get(PINYIN_KEYBOARD)).assertEqual('Keys14');
    });
  });
}
