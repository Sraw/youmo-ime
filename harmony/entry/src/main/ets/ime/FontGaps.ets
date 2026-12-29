// The emoji and characters the system's fonts lack, which are then no candidates. All are tested once for a system, its
// font and an app's version, a piece at a time between keys, and kept for the engines opened after.
import { FontTexts } from 'libyoumo_ohos.so';
import { SymbolPrefs } from './Symbols';

const VERSION = 'of';
const EMOJI = 'emoji';
const TEXT = 'text';
const PIECE = 100;

export interface FontGapsHost {
  prefs: SymbolPrefs;
  // of the system, its font and the app
  version: string;
  asks: () => FontTexts;
  lacks: (lacking: FontTexts) => void;
  // the emoji of these the font draws
  emoji: (all: string[]) => string[];
  // the places of the characters no font has
  text: (all: string[], turn: () => Promise<void>) => Promise<number[]>;
  // once nothing is being typed
  turn: () => Promise<void>;
}

/** This process's own, where the files do not open (as before the first unlock). */
export class FontGapsMemory implements SymbolPrefs {
  static readonly it: FontGapsMemory = new FontGapsMemory();
  private readonly kept: Map<string, string> = new Map();

  get(key: string): string {
    return this.kept.get(key) ?? '';
  }

  save(values: [string, string][]): void {
    values.forEach((kv: [string, string]) => this.kept.set(kv[0], kv[1]));
  }
}

const listOf = (s: string): string[] => s.length === 0 ? [] : s.split(' ');

export class FontGaps {
  private static asking: boolean = false;

  static async tell(host: FontGapsHost): Promise<void> {
    if (host.prefs.get(VERSION) === host.version) {
      host.lacks({ emoji: listOf(host.prefs.get(EMOJI)), text: listOf(host.prefs.get(TEXT)) });
      return;
    }
    if (FontGaps.asking) {
      return;
    }
    FontGaps.asking = true;
    try {
      await host.turn();
      const asks = host.asks();
      const emoji: string[] = [];
      for (let i = 0; i < asks.emoji.length; i += PIECE) {
        await host.turn();
        const piece = asks.emoji.slice(i, i + PIECE);
        const drawn = new Set(host.emoji(piece));
        piece.filter((e: string) => !drawn.has(e)).forEach((e: string) => emoji.push(e));
      }
      const text = (await host.text(asks.text, host.turn)).map((i: number) => asks.text[i]);
      // none read: nothing is known of the fonts
      if (asks.emoji.length > 0) {
        host.prefs.save([[EMOJI, emoji.join(' ')], [TEXT, text.join(' ')], [VERSION, host.version]]);
        host.lacks({ emoji: emoji, text: text });
      }
    } finally {
      FontGaps.asking = false;
    }
  }
}
