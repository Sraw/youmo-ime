import { audio } from '@kit.AudioKit';
import { describe, expect, it } from '@ohos/hypium';
import { ThemeSound } from 'libyoumo_ohos.so';
import { ThemeSounds } from '../main/ets/ime/ThemeSounds';

const USAGE: audio.StreamUsage = 1;

// refused by the check, so no pool is made for it
function sound(key: string, path: string): ThemeSound {
  return { key: key, path: path, ok: false };
}

export default function themeSoundsTest() {
  describe('ThemeSounds', () => {
    it('a_theme_since_left_whose_sounds_are_read_late_gives_none', 0, async (done: Function) => {
      let late: (s: ThemeSound[]) => void = () => {};
      ThemeSounds.use('A', () => new Promise<ThemeSound[]>((resolve: (s: ThemeSound[]) => void) => {
        late = resolve;
      }));
      ThemeSounds.sync(true, USAGE);
      ThemeSounds.use('B', () => Promise.resolve([sound('space', 'b.wav'), sound('keys', 'b-own.wav')]));
      ThemeSounds.sync(true, USAGE);
      await new Promise<void>((resolve: () => void) => setTimeout(resolve, 20));
      expect(ThemeSounds.given().join()).assertEqual('space');
      late([sound('letter', 'a.wav'), sound('keys', 'a-own.wav')]);
      await new Promise<void>((resolve: () => void) => setTimeout(resolve, 20));
      expect(ThemeSounds.given().join()).assertEqual('space');
      expect(ThemeSounds.has('a-own.wav')).assertUndefined();
      expect(ThemeSounds.has('b-own.wav')).assertEqual(false);
      ThemeSounds.sync(false, USAGE);
      expect(ThemeSounds.given().length).assertEqual(0);
      done();
    });
  });
}
