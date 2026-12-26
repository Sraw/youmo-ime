// The window a hardware keyboard types in (Hardware.ets), in the theme's colours: what is typed, the page of
// candidates numbered for the digits that pick them (across, or one a line), its highlighted one, and the keyboard icon
// that brings the touch keyboard back. With nothing typed the icon alone, which a finger drags.
import { CardHead, Engine, MenuLine } from 'libyoumo_ohos.so';
import { CANDIDATE_TEXT, holdMs } from './CandidateBar';
import { CandidateCard } from './CandidateCard';
import { css } from './scene/ScenePainter';
import { candidateHigh, HARDWARE, HardShown, readingStyle } from './Hardware';
import { windowColors } from './HardwareLook';
import { KeyFeedback } from './KeyFeedback';
import { LIVE, NOW, NowShown } from './LiveVariables';
import { keptHead } from './OverApp';
import { ReadingRoom, ReadPiece, ReadWord } from './Readings';
import { Shown, Typing } from './Typing';

@Entry
@ComponentV2
struct HardwarePage {
  @Local shown: Shown = Typing.shown;
  @Local hard: HardShown = HARDWARE.shown;
  @Local colors: Record<string, number> = windowColors();
  // each candidate's characters with their readings; none where it has none
  @Local pieces: ReadPiece[][] = [];
  // the held candidate's
  @Local menu: MenuLine[] = [];
  @Local card: CardHead | undefined = undefined;
  @Local menuOf: string = '';
  @Local now: NowShown = NOW;
  private menuCode: string = '';
  private menuAt: number = 0;

  @Monitor('shown.candidates', 'shown.preedit', 'shown.aux', 'shown.code', 'shown.said', 'shown.kept', 'shown.vertical', 'shown.hints', 'shown.readings', 'hard.said')
  changed(): void {
    this.measure();
    if (this.menuLeft()) {
      this.closeMenu();
    } else {
      HARDWARE.relayout();
    }
  }

  aboutToAppear(): void {
    this.measure();
  }

  aboutToDisappear(): void {
    HARDWARE.menuOpened(false);
    LIVE.none('hardware');
  }

  @Monitor('shown.theme', 'shown.dark')
  themed(): void {
    this.colors = windowColors();
  }

  private color(name: string, fallback: number): string {
    return css(this.colors[name] ?? fallback);
  }

  private ink(): string {
    return this.color('keyText', this.shown.dark ? 0xFFE8E8E8 : 0xFF202124);
  }

  private faint(): string {
    return this.color('candidateComment', 0xFF808080);
  }

  private px(): number {
    return this.getUIContext().fp2px(Typing.hardSettings().fontSize);
  }

  private wide(text: string, px: number): number {
    return this.getUIContext().getMeasureUtils().measureText({ textContent: text, fontSize: `${px}px` });
  }

  private measure(): void {
    const px = this.px();
    NOW.candidates('hardware', this.shown.live, Typing.candidateNow, (i: number, text: string) => this.wide(`${i + 1}.${text}`, px));
    const density = this.getUIContext().vp2px(1);
    const room = new ReadingRoom(px, readingStyle(), candidateHigh(px, density), density);
    this.pieces = this.shown.candidates.map((word: string, i: number): ReadPiece[] => {
      const readings = this.shown.readings[i] ?? [];
      return readings.length === 0 ? [] : room.pieces(word, readings, (t: string, at: number) => this.wide(t, at));
    });
    HARDWARE.widest = !this.vertical() ? 0 : Math.max(0, ...this.shown.candidates.map((word: string, i: number) => {
      const read = this.pieces[i];
      const hint = this.shown.hints[i] ?? '';
      return read.length === 0 ? this.wide(`${i + 1}.${word} ${hint}`, px) :
        this.wide(`${i + 1}. ${hint}`, px) + read.reduce((w: number, p: ReadPiece) => w + p.width, 0);
    }));
  }

  private vertical(): boolean {
    return Typing.hardSettings().vertical(this.shown.vertical);
  }

  private held(index: number, text: string): void {
    if (Typing.marking()) {
      return;
    }
    this.menu = Typing.menu(index, text, true);
    this.card = Typing.card((e: Engine) => e.card(index, text, true));
    this.menuOf = text;
    this.menuCode = this.shown.preedit;
    this.menuAt = index;
    if (this.menu.length > 0 || this.card !== undefined) {
      KeyFeedback.buzz(true);
    }
    this.menuChanged();
  }

  private closeMenu(): void {
    this.menu = [];
    this.card = undefined;
    this.menuChanged();
  }

  private menuChanged(): void {
    HARDWARE.menuOpened(this.menu.length > 0 || this.card !== undefined);
    HARDWARE.relayout();
  }

  private menuLeft(): boolean {
    return this.hard.menu && (this.shown.preedit !== this.menuCode || !this.shown.candidates.includes(this.menuOf));
  }

  private candColor(i: number): string {
    return i === this.shown.pageCursor ? this.color('accentKey', 0xFF1A73E8) : this.ink();
  }

  private topLine(): string {
    if (this.hard.said !== '') {
      return this.hard.said;
    }
    return this.shown.said !== '' ? this.shown.said : keptHead(this.shown) + this.shown.aux + (this.shown.code || this.shown.preedit);
  }

  // the code hint after the word and its reading, as the touch keyboard's bar shows them
  @Builder
  candidate(word: string, i: number) {
    Row() {
      if ((this.pieces[i] ?? []).length > 0) {
        this.part(`${i + 1}.`, this.candColor(i))
        ReadWord({ pieces: this.pieces[i], px: this.px(), color: this.candColor(i), readingColor: this.faint() })
      } else {
        Text(`${i + 1}.${this.now.word(i, word)}`).fontSize(`${this.px() * this.now.fit(i)}px`).fontColor(this.candColor(i)).maxLines(1)
      }
      if ((this.shown.hints[i] ?? '') !== '') {
        this.part(` ${this.shown.hints[i]}`, this.faint())
      }
    }
    .id(`cand-${i}`)
    .height(`${candidateHigh(this.px(), this.getUIContext().vp2px(1))}px`)
    .alignItems(VerticalAlign.Bottom)
    .accessibilityGroup(true)
    .accessibilityText(`${i + 1}.${this.now.word(i, word)}${(this.shown.hints[i] ?? '') === '' ? '' : ` ${this.shown.hints[i]}`}`)
    .onClick(() => {
      if (this.hard.menu) {
        this.closeMenu();
      } else {
        Typing.pick(i, word);
      }
    })
    .gesture(LongPressGesture({ duration: holdMs(this.shown.fieldStarts) }).onAction(() => this.held(i, word)))
  }

  @Builder
  part(text: string, color: string) {
    Text(text).fontSize(`${this.px()}px`).fontColor(color).maxLines(1)
  }

  // KeyboardPage's candidateMenu, under the candidates
  @Builder
  candidateMenu() {
    List() {
      ListItem() {
        if (this.card !== undefined) {
          CandidateCard({
            head: this.card,
            textSize: CANDIDATE_TEXT,
            accent: this.color('accentKey', 0xFF1A73E8),
            plain: this.ink(),
            faint: this.faint(),
            open: () => {
              this.card = Typing.card((e: Engine) => e.cardOpen());
            },
            pick: (row: number) => {
              this.card = Typing.card((e: Engine) => e.cardPick(row));
            },
            back: () => {
              this.card = Typing.card((e: Engine) => e.cardBack());
            },
            commit: () => {
              this.closeMenu();
              Typing.pick(this.menuAt, this.menuOf);
            },
            copy: (text: string) => {
              this.closeMenu();
              Typing.copy(text);
            }
          })
        } else {
          Text(this.menuOf).fontSize(16).fontWeight(FontWeight.Medium).fontColor(this.ink()).maxLines(1)
            .textOverflow({ overflow: TextOverflow.Ellipsis }).padding(10)
        }
      }
      ForEach(this.menu, (line: MenuLine) => {
        ListItem() {
          Text(line.label)
            .fontSize(16)
            .fontColor(line.enabled ? this.ink() : this.faint())
            .width('100%')
            .padding(10)
            .id(`menu-${line.id}`)
        }
        .accessibilityGroup(true)
        .enabled(line.enabled)
        .onClick(() => {
          if (line.enabled) {
            this.menu = line.then;
            if (line.then.length === 0) {
              this.card = undefined;
            }
            this.menuChanged();
            Typing.menuAct(line.id);
          }
        })
      }, (line: MenuLine) => `${line.id}`)
    }
    .id('hw-menu')
    .layoutWeight(1)
    .width('100%')
    .scrollBar(BarState.Auto)
  }

  @Builder
  keyboardIcon() {
    Text('⌨')
      .id('hw-keyboard')
      .fontSize(22)
      .fontColor(this.color('altKeyText', 0xFF808080))
      .textAlign(TextAlign.Center)
      .padding(8)
      .onClick(() => HARDWARE.leave())
      .gesture(PanGesture()
        .onActionStart((e: GestureEvent) => HARDWARE.dragStart(e.fingerList[0]?.globalDisplayX ?? 0, e.fingerList[0]?.globalDisplayY ?? 0))
        .onActionUpdate((e: GestureEvent) => HARDWARE.dragTo(e.fingerList[0]?.globalDisplayX ?? 0, e.fingerList[0]?.globalDisplayY ?? 0))
        .onActionEnd(() => HARDWARE.dragEnd())
        .onActionCancel(() => HARDWARE.dragEnd()))
  }

  build() {
    Row() {
      if (!HARDWARE.alone()) {
        Column({ space: 2 }) {
          Row({ space: 8 }) {
            Text(this.topLine())
              .id('preedit')
              .fontSize(15)
              .fontColor(this.ink())
              .maxLines(1)
              .textOverflow({ overflow: TextOverflow.Ellipsis })
              .layoutWeight(1)
              .onClick(() => {
                if (this.hard.said === '' && this.shown.said === '' && this.shown.kept !== '') {
                  Typing.writeKept();
                }
              })
            if (this.hard.said === '' && this.shown.said !== '' && this.shown.undoable) {
              Text(this.shown.act).id('hw-undo').fontSize(15).fontColor(this.color('pageAction', 0xFF1A73E8))
                .onClick(() => Typing.undoAct())
            }
          }
          if (this.vertical()) {
            Scroll() {
              Column() {
                ForEach(this.shown.candidates, (word: string, i: number) => {
                  this.candidate(word, i)
                }, (word: string, i: number) => `${i}:${word}`)
              }
              .id('hw-vertical')
              .alignItems(HorizontalAlign.Start)
            }
            .align(Alignment.TopStart)
            .scrollBar(BarState.Off)
            .height(`${this.hard.listHigh}px`)
          } else {
            Scroll() {
              Row({ space: 12 }) {
                ForEach(this.shown.candidates, (word: string, i: number) => {
                  this.candidate(word, i)
                }, (word: string, i: number) => `${i}:${word}`)
              }
            }
            .scrollable(ScrollDirection.Horizontal)
            .scrollBar(BarState.Off)
            .width('100%')
          }
          if (this.hard.menu) {
            this.candidateMenu()
          }
        }
        .layoutWeight(1)
        .alignItems(HorizontalAlign.Start)
      }
      this.keyboardIcon()
    }
    .id('hw-window')
    .width('100%')
    .height('100%')
    .justifyContent(FlexAlign.End)
    .alignItems(VerticalAlign.Top)
    .padding({ left: HARDWARE.alone() ? 0 : 10, right: HARDWARE.alone() ? 0 : 4, top: HARDWARE.alone() ? 0 : 4 })
    .borderRadius(10)
    .backgroundColor(this.color('background', this.shown.dark ? 0xFF303134 : 0xFFFFFFFF))
  }
}
