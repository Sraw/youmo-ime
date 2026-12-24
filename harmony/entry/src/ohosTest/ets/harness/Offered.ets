// What a page offers, the keyboard draws: for every setting that picks a keyboard or a layout, beside youmo-platforms'
// test, which sees no screen.
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { Typing } from '../../../main/ets/ime/Typing';

// each of [offered] stored under [key] as the page stores it, and the keyboard the next field opens on: `Keys18 Pinyin18`
export async function drawnOf(h: KeyboardHarness, key: string, offered: string[]): Promise<string[]> {
  const drawn: string[] = [];
  for (const value of offered) {
    await h.put(key, value);
    h.switchField(new FakeField());
    h.settle();
    drawn.push(`${value} ${Typing.shown.letters}`);
  }
  return drawn;
}
