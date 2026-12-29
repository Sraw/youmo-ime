// The commands' picker of 按键字符和快捷键 and 手势 (Android's CommandPicker): a tab a group, swiped sideways too, opened
// on the chosen command's; the tab holding it keeps a dot while another is open.
import { SwipeCommandGroup } from 'libyoumo_ohos.so';
import { commandGroupName, commandName } from './CommandNames';
import { tabOfCommand } from './KeySwipes';
import { BLUE, GREY, TEXT } from './Look';

// a row only added is not said as not selected
class ChosenSaid implements AttributeModifier<RowAttribute> {
  private choice: boolean;
  private chosen: boolean;

  constructor(choice: boolean, chosen: boolean) {
    this.choice = choice;
    this.chosen = chosen;
  }

  applyNormalAttribute(a: RowAttribute): void {
    if (this.choice) {
      a.accessibilitySelected(this.chosen);
    }
  }
}

// one choice: a command, or 无 over the tabs
@ComponentV2
export struct CommandRow {
  @Param @Require name: string;
  @Param note: string = '';
  @Param chosen: boolean = false;
  // one of a choice, said as chosen or not; else only added
  @Param choice: boolean = true;
  @Param pick: () => void = () => {};

  build() {
    Row({ space: 12 }) {
      Column({ space: 2 }) {
        Text(this.name).fontSize(16).fontColor(this.chosen ? BLUE : TEXT)
        if (this.note.length > 0) {
          Text(this.note).fontSize(13).fontColor(GREY)
        }
      }
      .alignItems(HorizontalAlign.Start)
      .layoutWeight(1)
      if (this.chosen) {
        Text('✓').fontSize(16).fontColor(BLUE).accessibilityLevel('no')
      }
    }
    .width('100%')
    .constraintSize({ minHeight: 48 })
    .padding({ left: 24, right: 24, top: 8, bottom: 8 })
    .accessibilityGroup(true)
    .attributeModifier(new ChosenSaid(this.choice, this.chosen))
    .onClick(() => this.pick())
  }
}

@ComponentV2
export struct CommandTabs {
  @Param @Require groups: SwipeCommandGroup[];
  // '': none of them
  @Param chosen: string = '';
  @Param choice: boolean = true;
  // said under a command's name: why it does nothing here
  @Param note: (command: string) => string = () => '';
  @Param pick: (command: string) => void = () => {};
  // the page's own, before its tabs' and rows' ids
  @Param @Require ids: string;
  @Local open: number = 0;
  private holds: number = -1;

  aboutToAppear(): void {
    this.holds = tabOfCommand(this.groups, this.chosen);
    this.open = Math.max(0, this.holds);
  }

  // a line of text and its underline, taller with larger text
  private barHeight(): number {
    const ui = this.getUIContext();
    return Math.max(48, ui.px2vp(ui.fp2px(15)) * 1.4 + 24);
  }

  @Builder
  tab(g: SwipeCommandGroup, i: number) {
    Column({ space: 6 }) {
      Row({ space: 4 }) {
        Text(commandGroupName(g.group)).fontSize(15).maxLines(1)
          .fontColor(i === this.open ? BLUE : TEXT)
          .fontWeight(i === this.open ? FontWeight.Medium : FontWeight.Normal)
        if (i === this.holds) {
          Circle({ width: 6, height: 6 }).fill(BLUE)
        }
      }
      Row().width(24).height(2).borderRadius(1).backgroundColor(i === this.open ? BLUE : Color.Transparent)
    }
    .justifyContent(FlexAlign.Center)
    .constraintSize({ minWidth: 48, minHeight: 48 })
    .padding({ left: 10, right: 10 })
    .accessibilityGroup(true)
    .accessibilityText(commandGroupName(g.group) + (i === this.holds ? '，有选中的命令' : ''))
    .accessibilitySelected(i === this.open)
    .id(`${this.ids}-group-${g.group}`)
  }

  build() {
    Tabs({ barPosition: BarPosition.Start, index: this.open }) {
      ForEach(this.groups, (g: SwipeCommandGroup, i: number) => {
        TabContent() {
          // opened where the chosen one is in sight
          List({ initialIndex: Math.max(0, g.commands.indexOf(this.chosen)) }) {
            ForEach(g.commands, (command: string) => {
              ListItem() {
                CommandRow({
                  name: commandName(command), note: this.note(command), chosen: command === this.chosen,
                  choice: this.choice,
                  pick: () => this.pick(command)
                })
              }
              .id(`${this.ids}-command-${command}`)
            }, (command: string) => command)
          }
          .width('100%')
          .height('100%')
          .scrollBar(BarState.Auto)
        }
        .tabBar(this.tab(g, i))
      }, (g: SwipeCommandGroup) => g.group)
    }
    // scrolls sideways where larger text leaves no room for them all
    .barMode(BarMode.Scrollable)
    .barHeight(this.barHeight())
    .onChange((i: number) => {
      this.open = i;
    })
    .width('100%')
    .height('100%')
  }
}
