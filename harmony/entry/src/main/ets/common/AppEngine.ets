// An engine of the app's own over the text pack, for what a page asks of the dictionary: it has no learning,
// which is the keyboard's alone.
import { common } from '@kit.AbilityKit';
import { text } from '@kit.ArkGraphics2D';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { CommonImport, CommonWord, Engine, importCommonWords, LentFile, openRareChars, Opener, RareChars, WordRows } from 'libyoumo_ohos.so';
import { OpenPack } from './Packs';
import { Settings, SettingsStore, Writer } from './Settings';
import { withPack } from './SystemPacks';
import { otherWork } from './TrialLists';

function appPack<T>(context: common.Context, use: (pack: OpenPack) => T): T {
  return withPack(SettingsStore.of(context, Writer.APP), context, use);
}

export function withEngine<T>(context: common.Context, use: (engine: Engine) => T): T {
  const engine = appPack<Engine | null>(context,
    (pack: OpenPack) => new Opener().within(pack.fd, pack.offset, pack.length, [], undefined, 0));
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
  return appPack<Promise<CommonImport>>(context,
    (pack: OpenPack) => importCommonWords(pack.fd, pack.offset, pack.length, list, file));
}

// why some of [rows] cannot be typed with the tables among the user's input methods, for their lines
export function cutShort(context: common.Context, rows: WordRows, s: Settings): Promise<void> {
  return appPack<Promise<void>>(context, (pack: OpenPack) =>
    rows.findCutShort(pack.fd, pack.offset, pack.length, [], s.methods, s.engineOptions(), s.rareChars));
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
    return appPack<Promise<RareChars | null>>(context,
      (pack: OpenPack) => openRareChars(pack.fd, pack.offset, pack.length, RARE_ASSETS.map(region), file));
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

// what undrawnOf found last, and of which characters in which font: neither changes from one opening of the page to the next
let undrawnFor: string = '';
let undrawn: number[] = [];

/** The places in [chars] of those the phone's fonts lack, [font] the system's now; a piece at a time, the page drawn between. */
export async function undrawnOf(chars: string[], font: string): Promise<number[]> {
  const asked = `${font}\n${chars.join('')}`;
  if (asked !== undrawnFor) {
    undrawn = await undrawnFound(chars);
    undrawnFor = asked;
  }
  return undrawn;
}

/** [undrawnOf] found anew; [turn] awaited before each piece, for one who types meanwhile. */
export async function undrawnFound(chars: string[], turn?: () => Promise<void>): Promise<number[]> {
  const out: number[] = [];
  for (let from = 0; from < chars.length; from += CHECKED) {
    await turn?.();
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
    await otherWork();
  }
  return out;
}
