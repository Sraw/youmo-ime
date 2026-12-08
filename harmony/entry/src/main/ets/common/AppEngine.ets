// An engine of the app's own over the HAP's text pack, for what a page asks of the dictionary: it has no learning,
// which is the keyboard's alone.
import { common } from '@kit.AbilityKit';
import { text } from '@kit.ArkGraphics2D';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { CommonImport, CommonWord, Engine, importCommonWords, LentFile, openRareChars, Opener, RareChars } from 'libyoumo_ohos.so';

// in the HAP's rawfile: the input method's sandbox is not the app's, so a pack the app imported is out of its sight
export const PACK_NAME = 'text.youmopack';

export function withEngine<T>(context: common.Context, use: (engine: Engine) => T): T {
  const resources = context.resourceManager;
  const raw = resources.getRawFdSync(PACK_NAME);
  let engine: Engine | null = null;
  try {
    engine = new Opener().within(raw.fd, raw.offset, raw.length, [], undefined, 0);
  } finally {
    resources.closeRawFdSync(PACK_NAME);
  }
  if (engine === null) {
    throw new Error('文字包打不开');
  }
  try {
    return use(engine);
  } finally {
    engine.close(0);
  }
}

// the common words file in [file], the caller's to close once this returns, laid over [list]
export function commonWordsImported(context: common.Context, list: CommonWord[], file: number): Promise<CommonImport> {
  const resources = context.resourceManager;
  const raw = resources.getRawFdSync(PACK_NAME);
  try {
    return importCommonWords(raw.fd, raw.offset, raw.length, list, file);
  } finally {
    resources.closeRawFdSync(PACK_NAME);
  }
}

// beside the pack for 生僻字屏蔽's grid: the levels, and the characters 拆字 types
const RARE_ASSETS = ['engine/charlevels.data', 'engine/chaizi.data'];

// 生僻字屏蔽's page over its file's text; null where the levels do not read
export function rareCharsOf(context: common.Context, file: string): Promise<RareChars | null> {
  const resources = context.resourceManager;
  const opened: string[] = [];
  const region = (name: string): LentFile => {
    const r = resources.getRawFdSync(name);
    opened.push(name);
    return { name: name, fd: r.fd, offset: r.offset, length: r.length };
  };
  try {
    const pack = region(PACK_NAME);
    return openRareChars(pack.fd, pack.offset, pack.length, RARE_ASSETS.map(region), file);
  } finally {
    opened.forEach((name: string) => resources.closeRawFdSync(name));
  }
}

// 35,000 take some 1.5 s on the emulator: a frame's worth at a time
const CHECKED = 250;

// the glyphs [chars] are drawn with, in order, 0 where no font has one
function glyphsOf(chars: string[]): number[] {
  const builder = new text.ParagraphBuilder({ textStyle: { fontSize: 10 } }, text.FontCollection.getGlobalInstance());
  builder.addText(chars.join(''));
  const paragraph = builder.build();
  paragraph.layoutSync(1e6);
  const glyphs: number[] = [];
  paragraph.getTextLines().forEach((line: text.TextLine) =>
    line.getGlyphRuns().forEach((run: text.Run) => run.getGlyphs().forEach((g: number) => glyphs.push(g))));
  return glyphs;
}

// the places in [chars] of those the phone's fonts lack; a piece at a time, the page drawn between
export async function undrawnOf(chars: string[]): Promise<number[]> {
  const out: number[] = [];
  for (let from = 0; from < chars.length; from += CHECKED) {
    const piece = chars.slice(from, from + CHECKED);
    const glyphs = glyphsOf(piece);
    // not one to a character, which says nothing of any: all taken as drawn
    if (glyphs.length === piece.length) {
      glyphs.forEach((g: number, i: number) => {
        if (g === 0) {
          out.push(from + i);
        }
      });
    } else {
      hilog.warn(0x5970, 'youmo', 'glyphs: %{public}d of %{public}d', glyphs.length, piece.length);
    }
    await new Promise<void>((done: () => void) => {
      setTimeout(done, 0);
    });
  }
  return out;
}
