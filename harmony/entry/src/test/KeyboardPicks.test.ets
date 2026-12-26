import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { FxSettings, PET_SPOTS } from '../main/ets/common/FxSettings';
import { appPuts, BUTTON_X, BUTTON_Y, chosen, KEYBOARDS_GEN, KEYBOARDS_SEEN, pickPuts, pickRemoves, SYMBOLS_LOCKED, withPicks } from '../main/ets/common/KeyboardPicks';
import { ENGLISH_KEYBOARD, PINYIN_KEYBOARD, PINYIN_LAYOUT, TABLE_LAYOUT } from '../main/ets/common/Layouts';
import { Settings } from '../main/ets/common/Settings';
import { spotKeys, styleKey } from '../main/ets/common/StyleSettings';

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
    it('the码表sLayoutPickedOnTheKeyboardGoesIntoABackupAndARestoresIsTheKeyboards', 0, () => {
      const app = new File();
      const ime = new File();
      keyboardPicks(app, ime, [[TABLE_LAYOUT, 'mine']]);
      const all = new Map<string, preferences.ValueType>(app.values);
      withPicks(all, ime.get);
      expect(all.get(TABLE_LAYOUT)).assertEqual('mine');
      appWrites(app, ime, [[TABLE_LAYOUT, 'androids']]);
      expect(chosen(app.get, ime.get)(TABLE_LAYOUT, '')).assertEqual('androids');
    });

    it('the_spot_the_pet_was_dragged_to_goes_into_a_backup_and_the_settings_read_it', 0, () => {
      const app = new File();
      const ime = new File();
      keyboardPicks(app, ime, [[PET_SPOTS, '@1;dock-full=0.25,0.5']]);
      expect(FxSettings.from(chosen(app.get, ime.get)).petSpots).assertEqual('@1;dock-full=0.25,0.5');
      const all = new Map<string, preferences.ValueType>(app.values);
      withPicks(all, ime.get);
      expect(all.get(PET_SPOTS)).assertEqual('@1;dock-full=0.25,0.5');
      // a restore's spots are the keyboard's from then on
      appWrites(app, ime, [[PET_SPOTS, '@1']]);
      expect(FxSettings.from(chosen(app.get, ime.get)).petSpots).assertEqual('@1');
    });

    it('the_symbol_panels_lock_and_the_hardware_buttons_place_go_into_a_backup_and_come_back', 0, () => {
      const app = new File();
      const ime = new File();
      keyboardPicks(app, ime, [[SYMBOLS_LOCKED, true], [BUTTON_X, 0.25], [BUTTON_Y, 0.5]]);
      const read = Settings.from(app.get, ime.get);
      expect(`${read.symbolsLocked} ${read.buttonX} ${read.buttonY}`).assertEqual('true 0.25 0.5');
      const all = new Map<string, preferences.ValueType>(app.values);
      withPicks(all, ime.get);
      expect(`${all.get(SYMBOLS_LOCKED)} ${all.get(BUTTON_X)} ${all.get(BUTTON_Y)}`).assertEqual('true 0.25 0.5');
      appWrites(app, ime, [[SYMBOLS_LOCKED, false], [BUTTON_X, -1], [BUTTON_Y, -1]]);
      const restored = Settings.from(app.get, ime.get);
      expect(`${restored.symbolsLocked} ${restored.buttonX} ${restored.buttonY}`).assertEqual('false -1 -1');
    });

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

    it('the_keyboards_style_and_floating_place_go_into_a_backup_and_come_back_from_one', 0, () => {
      const app = new File();
      const ime = new File();
      keyboardPicks(app, ime, [[styleKey(false), 'FLOATING'], [spotKeys(false)[0], 0.25]]);
      const all = new Map<string, preferences.ValueType>(app.values);
      withPicks(all, ime.get);
      expect(`${all.get(styleKey(false))} ${all.get(spotKeys(false)[0])}`).assertEqual('FLOATING 0.25');
      // restored: the backup's style is the keyboard's, its place kept where the backup has none
      appWrites(app, ime, [[styleKey(false), 'ONE_HANDED']]);
      const keys = chosen(app.get, ime.get);
      expect(`${keys(styleKey(false), '')} ${keys(spotKeys(false)[0], -1)}`).assertEqual('ONE_HANDED 0.25');
    });
  });
}
