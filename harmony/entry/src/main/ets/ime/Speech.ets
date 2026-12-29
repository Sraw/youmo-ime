// The drawn keys for the screen reader: a node a key, laid over the canvas only while touches explore. They take no
// touch themselves: what the reader lets through (a double tap held) is the canvas's, as any finger's.
import { accessibility } from '@kit.AccessibilityKit';
import { deviceInfo } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { DrawnKey, KeySaid, keysSaid } from 'libyoumo_ohos.so';
import BuildProfile from 'BuildProfile';
import { Box, KeyNode } from './scene/SceneBytes';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const BUNDLE = 'io.github.sraw.youmo';
// Android asks the system how long its user needs (getRecommendedTimeoutMillis); an app cannot ask here
const READ_MS = 15000;

/** Whether touches explore, as Android's isTouchExplorationEnabled; followed, so asking costs nothing. */
export class TouchGuide {
  private static now: boolean = false;
  private static followed: boolean = false;
  private static changed: () => void = () => {};
  private static readonly told = (on: boolean): void => {
    hilog.info(DOMAIN, TAG, 'touch guide told: %{public}s', on);
    TouchGuide.now = on;
    TouchGuide.changed();
  };

  static on(): boolean {
    return TouchGuide.now;
  }

  static follow(changed: () => void): void {
    TouchGuide.changed = changed;
    if (!TouchGuide.followed) {
      try {
        accessibility.on('touchGuideStateChange', TouchGuide.told);
        TouchGuide.followed = true;
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'touch guide: %{public}s', (e as Error).message);
      }
    }
    TouchGuide.look();
  }

  /** As a field starts: a change may go untold while the keyboard is away. */
  static look(): void {
    try {
      const on = accessibility.isOpenTouchGuideSync();
      if (on !== TouchGuide.now) {
        hilog.info(DOMAIN, TAG, 'touch guide: %{public}s', on);
        TouchGuide.now = on;
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'touch guide: %{public}s', (e as Error).message);
    }
  }

  /** How long a notice of ms stays: heard first, then its button reached. */
  static stays(ms: number): number {
    return TouchGuide.now ? Math.max(ms, READ_MS) : ms;
  }

  /** Read out at once; never what is typed, which the field tells the reader itself (a password's as dots). */
  static announce(text: string): void {
    if (!TouchGuide.now || text.length === 0) {
      return;
    }
    const event = new accessibility.EventInfo('announceForAccessibility', BUNDLE, 'common');
    event.textAnnouncedForAccessibility = text;
    // a uat build's test hears it here; a notice may name a word, so a release says nothing of it
    if (BuildProfile.DEBUG) {
      hilog.info(DOMAIN, TAG, 'announced: %{public}s', text);
    }
    accessibility.sendAccessibilityEvent(event).catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'announce: %{public}s', e.message);
    });
  }

  /** The reader goes on from the node [id]. */
  static goOnFrom(id: string): void {
    if (!TouchGuide.now) {
      return;
    }
    const event = new accessibility.EventInfo('requestFocusForAccessibility', BUNDLE, 'common');
    event.customId = id;
    accessibility.sendAccessibilityEvent(event).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'focus: %{public}s', e.message));
  }
}

/** A key's swipe that runs something, as the reader offers it (右滑：粘贴). */
export interface SpokenAction {
  words: string;
  run: () => void;
}

/** A node: where it is in px, what it says and does. */
@ObservedV2
export class SpokenKey {
  readonly id: string;
  @Trace words: string = '';
  @Trace state: string = '';
  @Trace box: Box = new Box(0, 0, 0, 0);
  @Trace clicks: boolean = false;
  @Trace actions: SpokenAction[] = [];
  click: () => void = () => {};

  constructor(id: string) {
    this.id = id;
  }
}

/** A key drawn again keeps its node, and with it the reader's focus; [prefix] keeps another board's same key ids apart. */
export function spoken(was: SpokenKey[], keys: KeyNode[], numberPad: boolean, left: number, top: number,
  click: (key: KeyNode) => void, actions: (key: KeyNode) => SpokenAction[] = () => [], prefix: string = ''): SpokenKey[] {
  const drawn = keys.map((k: KeyNode): DrawnKey => {
    const b = k.bounds;
    return {
      id: k.id, role: k.role, label: k.label, named: k.a11y, states: k.states, bounds: [b.left, b.top, b.right, b.bottom],
      longPress: k.actions.get('long-press')
    };
  });
  return keysSaid(drawn, numberPad).map((said: KeySaid, i: number) => {
    const key = keys[i];
    // a split keyboard has Space twice
    const id = prefix + (key.copy === 0 ? key.id : `${key.id}#${key.copy}`);
    const node = was.find((w: SpokenKey) => w.id === id) ?? new SpokenKey(id);
    const b = said.bounds;
    node.words = said.words;
    node.state = said.state;
    node.box = new Box(b[0] + left, b[1] + top, b[2] + left, b[3] + top);
    node.clicks = said.clicks;
    node.click = () => click(key);
    node.actions = actions(key);
    return node;
  });
}

// a key's swipes as the reader's custom actions: those are HarmonyOS 26's (API 26), so set only there
class KeyActions implements AttributeModifier<TextAttribute> {
  private readonly actions: SpokenAction[];

  constructor(actions: SpokenAction[]) {
    this.actions = actions;
  }

  applyNormalAttribute(instance: TextAttribute): void {
    if (deviceInfo.sdkApiVersion >= 26) {
      instance.accessibilityCustomActions(this.actions.map((a: SpokenAction) => {
        const action: AccessibilityCustomAction = { name: a.words, onAction: a.run };
        return action;
      }));
    }
  }
}

@ComponentV2
export struct SpokenKeys {
  @Param keys: SpokenKey[] = [];

  private vp(px: number): number {
    return this.getUIContext().px2vp(px);
  }

  build() {
    Stack() {
      ForEach(this.keys, (k: SpokenKey) => {
        // its words unseen: a reader and uitest's dumpLayout both read a Text's
        Text(k.state.length > 0 ? `${k.words}，${k.state}` : k.words)
          .fontSize(1)
          .fontColor(Color.Transparent)
          .id(`say-${k.id}`)
          .position({ x: this.vp(k.box.left), y: this.vp(k.box.top) })
          .width(this.vp(k.box.right - k.box.left))
          .height(this.vp(k.box.bottom - k.box.top))
          .hitTestBehavior(HitTestMode.None)
          .accessibilityLevel('yes')
          .enabled(k.clicks)
          .onClick(() => k.click())
          .attributeModifier(new KeyActions(k.actions))
      }, (k: SpokenKey) => k.id)
    }
    .width('100%')
    .height('100%')
    .hitTestBehavior(HitTestMode.None)
  }
}
