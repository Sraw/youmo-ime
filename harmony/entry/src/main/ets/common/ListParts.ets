// What the pages of the user's lists share: a row that can be picked, the bar's buttons while some are, and 撤销.
import { GREY, RED } from './Look';

@Builder
function nothing() {
}

/** A row of a list several of whose rows can be picked at once; [end] what it has at its end while none is. */
@ComponentV2
export struct PickLine {
  // the text's id
  @Param name: string = '';
  @Param text: string = '';
  @Param detail: string = '';
  @Param textSize: number = 16;
  // greyed, as one turned off
  @Param faint: boolean = false;
  @Param selecting: boolean = false;
  @Param picked: boolean = false;
  // its [end] is tapped apart, so a screen reader is not to read the row as one
  @Param parts: boolean = false;
  @BuilderParam end: () => void = nothing;

  build() {
    Row({ space: 16 }) {
      Column({ space: 2 }) {
        Text(this.text).fontSize(this.textSize).fontColor(this.faint ? GREY : undefined).id(this.name)
        if (this.detail.length > 0) {
          Text(this.detail).fontSize(13).fontColor(GREY)
        }
      }
      .alignItems(HorizontalAlign.Start)
      .layoutWeight(1)

      if (this.selecting) {
        // the row takes the tap: the box only shows it
        Checkbox().select(this.picked).hitTestBehavior(HitTestMode.None)
      } else {
        this.end()
      }
    }
    .width('100%')
    .padding({ top: 10, bottom: 10 })
    .accessibilityGroup(this.selecting || !this.parts)
    .accessibilityText(this.detail.length > 0 ? `${this.text}，${this.detail}` : this.text)
    .accessibilityChecked(this.selecting ? this.picked : undefined)
  }
}

/** The page bar's end while rows are picked. */
@ComponentV2
export struct PickButtons {
  @Param @Require name: string;
  @Param removal: string = '删除';
  @Param @Require all: () => void;
  @Param @Require remove: () => void;

  build() {
    Row() {
      Button('全选').buttonStyle(ButtonStyleMode.TEXTUAL).onClick(() => this.all()).id(`${this.name}-all`)
      Button(this.removal).buttonStyle(ButtonStyleMode.TEXTUAL).fontColor(RED).onClick(() => this.remove()).id(`${this.name}-remove`)
    }
  }
}

/** Under the list: what was done, and 撤销. */
@ComponentV2
export struct UndoLine {
  @Param @Require name: string;
  @Param @Require said: string;
  @Param @Require undo: () => void;

  build() {
    Row() {
      Text(this.said).fontSize(15).layoutWeight(1).id(`${this.name}-gone`)
      Button('撤销').buttonStyle(ButtonStyleMode.TEXTUAL).onClick(() => this.undo()).id(`${this.name}-undo`)
    }
    .width('100%')
    .padding({ top: 8, bottom: 8 })
  }
}

export function pickedSaid(n: number): string {
  return `已选 ${n} 个`;
}

/** [picked] with [item] in or out: another set, as a page's state is told of. */
export function toggled<T>(picked: Set<T>, item: T): Set<T> {
  const out = new Set(picked);
  if (!out.delete(item)) {
    out.add(item);
  }
  return out;
}
