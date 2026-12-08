// The keyboard's choices of board, scene input and key sends that need no canvas nor engine, apart so they are tested.

/**
 * The board drawn for the letters: the nine keys for pinyin where chosen, but the 26 where keys type themselves (a
 * password's, an email's or an address's field, or no engine), as Android turns to its full English keyboard there.
 */
export function shownBoard(board: string, nine: boolean, english: boolean, plain: boolean): string {
  return board === 'Text' && nine && !english && !plain ? 'Nine' : board;
}

/** ShiftSeparator.on: 分词 takes Shift's place while pinyin is typed (the scene's `composing`). */
export function separating(english: boolean, preedit: string): boolean {
  return !english && preedit.length > 0;
}

/**
 * T9Keyboard.resolve and coded: while typing every digit is its code (`code`, the engine's) and 1 the separator;
 * idle, 2–9 start the spelling and 1, 0 type themselves (1 its first mark); a plain field's digits are digits.
 */
export function nineSend(digit: string, composing: boolean, plain: boolean,
  code: (digit: number) => string | null): string {
  if (!plain && digit === '1') {
    return composing ? "'" : ',';
  }
  const coded = plain || (digit === '0' && !composing) ? null : code(Number(digit));
  return coded ?? digit;
}

export class ReturnFace {
  readonly icon: string;
  readonly label: string;

  constructor(icon: string, label: string) {
    this.icon = icon;
    this.label = label;
  }
}

const ENTER = new ReturnFace('enter', '回车');
// ReturnKeyAppearance by the field's action, SceneIcons' names
const RETURNS: Map<string, ReturnFace> = new Map([
  ['go', new ReturnFace('go', '前往')], ['search', new ReturnFace('search', '搜索')],
  ['send', new ReturnFace('send', '发送')], ['next', new ReturnFace('next', '下一项')],
  ['done', new ReturnFace('done', '完成')], ['previous', new ReturnFace('previous', '上一项')]
]);

/** ReturnKeyDrawableComponent: the field's action on Return, but plain Return while something is typed. */
export function returnFace(action: string, composing: boolean): ReturnFace {
  return composing ? ENTER : RETURNS.get(action) ?? ENTER;
}
