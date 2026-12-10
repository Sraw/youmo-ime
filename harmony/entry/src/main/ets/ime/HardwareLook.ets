// The hardware keyboard's window in the theme's colours, as Android's CandidatesView takes them from the theme: its
// HardwarePage is a page of its own, without the touch keyboard's.
import { util } from '@kit.ArkTS';
import { fileIo } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { SceneTheme } from 'libyoumo_ohos.so';
import { Typing } from './Typing';

let readKey: string = '';
let read: Record<string, number> = {};

/** The theme drawn's colours by name (0xAARRGGBB), read again only when the theme changes. */
export function windowColors(): Record<string, number> {
  const drawn = Typing.drawnTheme;
  if (drawn.key === readKey) {
    return read;
  }
  try {
    const own = drawn.dir.length > 0;
    const res = Typing.resourcesOf();
    const text = own ? fileIo.readTextSync(`${drawn.dir}/theme.xml`) : res === undefined ? '' :
      util.TextDecoder.create('utf-8').decodeToString(res.getRawFileContentSync(`scene/${drawn.name}.xml`));
    read = new SceneTheme(text, drawn.dark, {}, {}, own ? drawn.dir : undefined).colors();
    readKey = drawn.key;
  } catch (e) {
    hilog.error(0x5970, 'youmo', 'hardware window theme: %{public}s', (e as Error).message);
  }
  return read;
}
