import { text } from '@kit.ArkGraphics2D';
import { hilog } from '@kit.PerformanceAnalysisKit';

const SIZE = 24;

// one emoji to the eye: laid out as wide as one, so joined. Parts the system's font cannot join are side by side, and
// glyph 0 is what no font has
export class EmojiShows {
  private readonly known: Map<string, boolean> = new Map();

  // many at once, a line each: a layout to each one takes many times as long
  learn(emoji: string[]): void {
    const unknown = emoji.filter((e: string) => !this.known.has(e));
    if (unknown.length === 0) {
      return;
    }
    const builder = new text.ParagraphBuilder({ textStyle: { fontSize: SIZE } }, text.FontCollection.getGlobalInstance());
    builder.addText(['😀'].concat(unknown).join('\n'));
    const paragraph = builder.build();
    paragraph.layoutSync(1e6);
    const lines = paragraph.getTextLines();
    if (lines.length !== unknown.length + 1) {
      hilog.warn(0x5970, 'youmo', 'emoji: %{public}d lines of %{public}d', lines.length, unknown.length + 1);
      unknown.forEach((e: string) => this.known.set(e, true));
      return;
    }
    const one = lines[0].getTypographicBounds().width;
    unknown.forEach((e: string, i: number) => {
      const line = lines[i + 1];
      this.known.set(e, Math.abs(line.getTypographicBounds().width - one) < 1 && line.getGlyphRuns()[0]?.getGlyphs()[0] !== 0);
    });
  }

  shows(emoji: string): boolean {
    this.learn([emoji]);
    return this.known.get(emoji) === true;
  }
}
