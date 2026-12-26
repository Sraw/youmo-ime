// The first-run guide and the versions' intros: what opening the app shows (youmo-settings' guide), kept in the app's
// settings as Android keeps it, and the walk through its pages.
import {
  guideChange, guideClassify, guideDecide, guideFeatures, GuideKept, guideLandOn, guideMayShowIntro, guidePages, guidePicks,
  GuidePicks, guideSaid, GuideSaid, guideSetup, GuideShows, guideToggled, IntroShown, introVersions, versionIntro
} from 'libyoumo_ohos.so';
import { ENABLED_METHODS, SHUANGPIN_SCHEME, storedAs } from './InputMethods';
import { CUSTOM, keyboardPuts, LayoutWrite } from './Layouts';
import { INTRO_SEEN, GUIDE_PENDING, GUIDE_STEP, INTRO_NEVER, Settings } from './Settings';
import { listsOf } from './Words';

export const GUIDE_PAGE = 'pages/Guide';
const FEATURE = 'f:';

type Put = [string, string | boolean];

/** When to ask what to show, told by the ability: at an opening and a return to the front, never back from a page. */
export class GuideTurn {
  static due: boolean = false;
  static by: string = 'launcher';
  // left by 跳过 or back in this process, with the keyboard not ready: asked again in the next
  static skipped: boolean = false;

  /** [route]: for a page the keyboard asked for, or a file another app opens with this one. */
  static opened(route: boolean): void {
    GuideTurn.due = true;
    GuideTurn.by = route ? 'keyboardRoute' : 'launcher';
  }

  static take(): string {
    GuideTurn.due = false;
    const by = GuideTurn.by;
    GuideTurn.by = 'launcher';
    return by;
  }
}

/** What GUIDE_PAGE is opened with; [enabled]: the keyboard is on; [version]: that version's intro from 关于. */
export interface GuideAsk {
  enabled?: boolean;
  shows?: GuideShows;
  version?: string;
}

/** The state kept, judged first where none is: a new install is led, one typed with before told of what is new. The keyboard
 * on or having written says that only where the app is [updated]: a new user may turn it on, and type, first. */
export function guideKept(s: Settings, enabled: boolean, updated: boolean, importedPack: boolean, put: (puts: Put[]) => void): GuideKept {
  if (s.introSeen !== undefined) {
    return { introSeen: s.introSeen, introNever: s.introNever, guidePending: s.guidePending, guideStep: s.guideStep };
  }
  const kept = guideClassify(s.written || updated && (enabled || s.imeWritten) || listsOf(s.words).at > 0, importedPack);
  put([[GUIDE_PENDING, kept.guidePending], [GUIDE_STEP, kept.guideStep], [INTRO_SEEN, kept.introSeen ?? '']]);
  return kept;
}

export function picksNow(s: Settings): GuidePicks {
  return { ims: s.methods, keyboard: s.pinyinKeyboard, scheme: s.scheme };
}

/** What to show at an opening [by]; [layout]: pinyin's keyboard now, read only where an intro may be due. */
export function guideOpens(kept: GuideKept, now: GuidePicks, enabled: boolean, selected: boolean, skipped: boolean, by: string,
  layout: () => string): GuideShows {
  const has = guideMayShowIntro(kept, by) ? guideFeatures(now, now, layout()) : [];
  return guideDecide(kept, enabled, selected, skipped, by, has);
}

/** The walk through the pages: `welcome`, `enable`, `select`, `ims`, and `f:<id>` for a feature's. */
export class GuideWalk {
  readonly kind: string;
  private readonly intro: IntroShown[];
  private readonly fixed: string[];
  now: GuidePicks;
  picks: GuidePicks;
  layout: string;
  page: string = '';
  private turning: boolean = false;

  constructor(ask: GuideAsk, now: GuidePicks, layout: string, enabled: boolean) {
    this.now = now;
    this.picks = guidePicks(now);
    this.layout = layout;
    const shows = ask.shows;
    this.kind = shows?.kind ?? 'version';
    this.intro = shows?.pages ?? [];
    const own = shows === undefined ? versionIntro(ask.version ?? '', false).map((p: GuideSaid) => p.id) :
      this.intro.map((p: IntroShown) => p.id);
    // the system's two steps, alone or before an intro
    const steps = shows?.system ? guideSetup().filter((p: string) => p === 'enable' || p === 'select') : [];
    this.fixed = steps.concat(own.map((id: string) => FEATURE + id));
    const all = this.pages();
    const at = this.kind === 'full' ? guideLandOn(shows?.startAt ?? '', all) : steps.length > 0 && enabled ? 1 : 0;
    this.page = all[Math.max(0, at)] ?? '';
  }

  /** The guide's feature pages follow what is ticked. */
  pages(): string[] {
    return this.kind !== 'full' ? this.fixed :
      guideSetup().concat(guidePages(guideFeatures(this.picks, this.now, this.layout), false).map((p: GuideSaid) => FEATURE + p.id));
  }

  /** [turn], none where one still runs: a second tap while the ticks are written turned past a page. */
  async alone(turn: () => Promise<void>): Promise<void> {
    if (this.turning) {
      return;
    }
    this.turning = true;
    try {
      await turn();
    } finally {
      this.turning = false;
    }
  }

  at(): number {
    return this.pages().indexOf(this.page);
  }

  isLast(): boolean {
    return this.at() === this.pages().length - 1;
  }

  said(): GuideSaid | undefined {
    return this.page.startsWith(FEATURE) ? guideSaid([this.page.substring(FEATURE.length)], false)[0] : undefined;
  }

  title(): string {
    switch (this.page) {
      case 'welcome':
        return '欢迎使用幽默输入法';
      case 'enable':
        return '启用输入法';
      case 'select':
        return '选为默认输入法';
      case 'ims':
        return '选中文输入法';
      default:
        return this.said()?.title ?? '';
    }
  }

  /** What a screen reader says as the page comes. */
  heard(): string {
    return `第 ${this.at() + 1} 页，共 ${this.pages().length} 页，${this.title()}`;
  }

  /** A ticked method's state for a screen reader. */
  tickSays(im: string): string {
    const at = this.picks.ims.indexOf(im);
    return at < 0 ? '' : `已选，第 ${at + 1} 个`;
  }

  /** Said over a page where several versions' are shown. */
  version(): string {
    return this.intro.find((p: IntroShown) => FEATURE + p.id === this.page)?.version ?? '';
  }

  /** What leaves this page or the rest out; '' where there is nothing to. */
  skipSays(enabled: boolean, selected: boolean): string {
    if (this.page === 'welcome') {
      return '跳过引导';
    }
    if (this.page.startsWith(FEATURE)) {
      return this.kind === 'version' ? '' : '跳过介绍';
    }
    return this.page === 'enable' && enabled || this.page === 'select' && selected ? '' : '跳过';
  }

  /** 跳过 ends the walk here: with the welcome, the features, and the two steps alone. */
  skipEnds(): boolean {
    return this.page === 'welcome' || this.page.startsWith(FEATURE) || this.kind === 'system' || this.isLast();
  }

  toggle(im: string): void {
    this.picks = guideToggled(this.picks, im);
  }

  /** The user's now, read again. Changed under the guide, by a restore, it takes the ticks' place, touched or not: written
   * on the way on, they would undo it. */
  read(now: GuidePicks, layout: string): void {
    if (JSON.stringify(now) !== JSON.stringify(this.now)) {
      this.picks = guidePicks(now);
    }
    this.wrote(now, layout);
  }

  /** The user's now, by the guide's own hand: the ticks stay. */
  wrote(now: GuidePicks, layout: string): void {
    this.now = now;
    this.layout = layout;
  }

  /** What leaving 选中文输入法 forwards writes, taken as written; empty for nothing. */
  writes(): Put[] {
    const change = guideChange(this.picks, this.now);
    if (change === null || change === undefined) {
      return [];
    }
    const puts: Put[] = [];
    if (change.enabled) {
      puts.push([ENABLED_METHODS, JSON.stringify(change.enabled)]);
    }
    if (change.scheme) {
      puts.push([storedAs(SHUANGPIN_SCHEME), change.scheme]);
    }
    if (change.keyboard) {
      puts.push(...keyboardPuts('pinyin', change.keyboard, '').map((w: LayoutWrite): Put => [w[0], w[1] as string]));
    }
    return puts;
  }

  /** To write once [page] is on screen: an intro is seen as its first page shows, not on the steps before it. */
  shown(seen: string | undefined): Put[] {
    if (this.kind === 'full') {
      return [[GUIDE_STEP, this.page]];
    }
    return this.kind === 'intro' && this.page.startsWith(FEATURE) && seen !== undefined ? [[INTRO_SEEN, seen]] : [];
  }

  /** The guide's end has seen the newest intro: its feature pages stood in for it. */
  ended(): Put[] {
    return this.kind === 'full' ? [[GUIDE_PENDING, false], [INTRO_SEEN, introVersions().pop() ?? '']] : [];
  }

  /** Pinyin on a layout of the user's: shown as kept, never picked anew. */
  customKept(): boolean {
    return this.now.keyboard === CUSTOM;
  }
}

export function neverAgain(on: boolean): Put {
  return [INTRO_NEVER, on];
}
