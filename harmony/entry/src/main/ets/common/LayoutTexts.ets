// LayoutTexts: a check's findings in words, the import's confirm and refusal, 信息.
import type { LayoutAction, LayoutFinding, LayoutReport, UserLayout } from 'libyoumo_ohos.so';
import { acts } from '../ime/KeyRules';
import { slotNames, SLOTS } from './Layouts';

// LayoutImport.SHOWN: the rest only counted
const SHOWN = 5;

// the findings said by their arguments alone, %1 and %2
const FINDINGS: Record<string, string> = {
  'read': '读不进来：%1',
  'newer': '需要幽默输入法 %1 或更新（min-app）',
  'id-length': 'id「%1」太长：最多 %2 个字符',
  'id-built-in': 'id「%1」和 App 自带的键盘或片段重名，换一个',
  'id-prefix': 'id「%1」是 App 按键名的前缀，换一个',
  'name-length': '名字（name）要 1–%2 个字符',
  'family': 'family「%1」不认：只能是 letters、grouped、nine、number、symbols',
  'too-many-keys': '键太多：%1 个，最多 %2',
  'commit-long': '点按打出的文字太长：一个最多 %1 个字符',
  'too-many-commits': '打出一段文字的动作太多：%1 个，最多 %2',
  'label-long': '键「%1」显示的字太长：最多 %2 个字符',
  'include': 'App 没有叫「%1」的片段（include 只能引用 App 自带的）',
  'layout-target': '「%1」切换到的面板 App 没有',
  'scene': '在「%1」排不出来：%2',
  'blank': '键「%1」在「%2」什么都不显示（没有字也没有图标）',
  'name-no-slash': '按键名「%1」不是 App 的：新键的名字写成「布局 id/键 id」',
  'name-prefix': '按键名「%1」用了 App 的前缀，App 却没有这个键',
  'groups': '字母分组不对：%1',
  'hidden-chars': '%1 里有看不见的字符（控制字符、方向字符、零宽字符或换行）',
  'command': '键 %1 的 %2 是命令：字母键和空格只能用底稿同一个键上有的命令',
  'narrow': '键「%1」很窄，可能不好按',
  'commits': '%1 个键点按打出写死的文字',
  'theme-blank': '当前主题下这个键什么都不显示：%1',
  'unnamed': '键「%1」没有按键名（shortcut=）：在 App 里改不了它的长按、上下滑',
  'gap-look': '空位（gap）的 look=、class= 不起作用',
  'backspace-top': 'backspace-top 只在展开候选右边那一列成立，这块键盘上一直不成立',
  'pad-letters': '键「%1」打出的是字母：数字输入框多半不收字母',
  'split-scaled': '分体时这一行在「%2」有 %1 个键，不是 9 或 10 个，分不成左右两半，只能整行缩小',
  'scroll-tight': '滑动列太挤：一项不到 20 dp，减少 show= 或加宽'
};

const LACKS: Record<string, string> = {
  'backspace': '没有 ⌫：删不了字，打拼音时打错的字母去不掉',
  'enter': '没有回车：换不了行，也按不了发送、搜索',
  'back': '没有返回键：回字母键盘要收起键盘再点输入框；数字输入框里一直是这块',
  'panel-back': '没有返回键：回字母键盘要收起键盘再点输入框',
  'lang': '没有地球键：拼音和英文之间换不了',
  'lang-no-space': '没有地球键：拼音和英文之间换不了；也没有空格',
  'space': '没有空格键：打不出空格',
  'shift': '没有 Shift：打不出大写',
  'digits': '没有数字键 %1',
  'letters': '没有字母 %1（密码框里也用这块键盘）',
  'nine-side': '没有九键左列的位置：左列不显示',
  'symbol-categories': '没有符号分类的位置：分类不显示',
  'symbol-grid': '没有符号格子的位置：没有符号可选',
  'pad-digits': '数字输入框里键盘直接是这块，打不出 %1'
};

const BOARDS: Record<string, string> = {
  'qwerty': '全键盘', 'k14': '14 键', 'k18': '18 键', 'luan17': '乱序17', 'nine': '九键', 'zhuyin': '注音全键盘', 'zhuyin-nine': '注音九键',
  'stroke': '笔画', 'number': '数字键盘', 'symbols': '符号面板', 'emoji': '表情', 'emoticon': '颜文字', 'emoji-search': '表情搜索',
  'expanded-side': '展开候选', 'number-row': '数字行', 'Number': '数字键盘', 'Symbol': '符号面板'
};
const ROLES: Record<string, string> = { 'symbols': '符', 'back': '返回', 'numbers': '123' };

function filled(text: string, args: string[]): string {
  return text.replace(/%([12])/g, (all: string, n: string) => args[Number(n) - 1] ?? '');
}

// 「是 18 键的键」: spaced only where it begins or ends with a digit or Latin letter
function spaced(name: string): string {
  return `${/^[0-9A-Za-z]/.test(name) ? ' ' : ''}${name}${/[0-9A-Za-z]$/.test(name) ? ' ' : ''}`;
}

function words(f: LayoutFinding): string {
  const a = f.args;
  const first = a[0] ?? '';
  const board = spaced(BOARDS[a[1] ?? ''] ?? a[1] ?? '');
  switch (f.key) {
    case 'based-on':
      return first.length === 0 ? '缺 based-on：从哪块内置键盘改来' : `based-on「${first}」不认：只能是 qwerty、k14、k18、nine、number、symbols`;
    case 'too-big':
      return `文件 ${first} 字节，超过 ${Math.floor(Number(a[1] ?? 0) / 1024)} KB`;
    case 'no-way':
      return `没有键能切到${a.map((b: string) => BOARDS[b] ?? b).join('、')}`;
    case 'held':
      return `${first} 是${board}的键，这里写的长按、角标、滑动不起作用`;
    case 'held-letters':
      return `${first} 是${board}的键，长按跟它走，不按这里写的字母；要用这些字母，给它起个自己的键名`;
    case 'held-popups':
      return `这里写的 popups= 不起作用，跟${spaced(BOARDS[first] ?? first)}一样`;
    case 'pad-lacks':
      return `数字键盘缺 ${a[1] ?? ''}：数字框里打不出来（比如金额的负号、小数点）`;
    case 'lacks':
      return LACKS[first] === undefined ? `少了键：${a.join(' ')}` : filled(LACKS[first], [a[1] ?? '']);
    case 'base':
      return `App 没有这块底稿：${BOARDS[first] ?? first}`;
    case 'bottom-left':
      return `左下角通常是 ${first.split(' ').filter((r: string) => r.length > 0).map((r: string) => ROLES[r] ?? r).join('、')}（和 App 自带的一样）`;
    default:
      return FINDINGS[f.key] === undefined ? [f.key].concat(a).join(' ') : filled(FINDINGS[f.key], a);
  }
}

export function findingSaid(f: LayoutFinding): string {
  return f.line > 0 ? `第 ${f.line} 行：${words(f)}` : words(f);
}

// its first errors, and how many more
export function refusedSaid(r: LayoutReport): string {
  const lines = r.errors.slice(0, SHOWN).map((f: LayoutFinding) => `· ${findingSaid(f)}`);
  return lines.concat(r.errors.length > SHOWN ? [`……还有 ${r.errors.length - SHOWN} 条`] : []).join('\n');
}

function metaSaid(l: UserLayout): string[] {
  const line = (label: string, v: string | null | undefined): string[] => v === undefined || v === null ? [] : [`${label}：${v}`];
  return line('作者', l.author).concat(line('版本', l.version), line('许可', l.license), line('说明', l.description));
}

function commitsSaid(commits: string[]): string {
  const listed = commits.slice(0, SHOWN).map((c: string) => `「${c}」`).join('、');
  return commits.length > SHOWN ? `${listed}，还有 ${commits.length - SHOWN} 个` : listed;
}

// what it is for, of the input methods this keyboard has (SLOTS; English no nine keys)
function usedFor(l: UserLayout, r: LayoutReport): string {
  const what = l.family === 'number' ? '数字键盘' : l.family === 'symbols' ? '符号面板' :
    `${slotNames(SLOTS.filter((s: string) => r.ims.includes(s) && (s === 'pinyin' || l.family === 'letters')))}的键盘`;
  return `能用在：${what}${l.family === 'grouped' ? '（鸿蒙版还没有 14 键、18 键，现在用不了）' : ''}`;
}

function warnings(r: LayoutReport): string[] {
  const said = r.warnings.filter((f: LayoutFinding) => f.key !== 'commits').map((f: LayoutFinding) => `· ${findingSaid(f)}`);
  return said.length === 0 ? [] : ['注意：'].concat(said);
}

const GESTURES: Record<string, string> = {
  'send': '点按', 'swipe-up': '上滑', 'swipe-down': '下滑', 'long-press': '长按', 'double-tap': '双击', 'item': '长按里的一项', 'menu': '长按菜单'
};

// the keys of which something is not done here
function undone(r: LayoutReport): string[] {
  const said = r.actions.filter((a: LayoutAction) => !acts(a.gesture, a.action))
    .map((a: LayoutAction) => `「${a.key}」${GESTURES[a.gesture] ?? a.gesture}`);
  const each = Array.from(new Set(said));
  return each.length === 0 ? [] :
    [`鸿蒙版还不支持这些键的动作：${each.slice(0, SHOWN).join('、')}${each.length > SHOWN ? `，还有 ${each.length - SHOWN} 个` : ''}`];
}

// [old] the layout it replaces, [back] what the input methods that cannot type on it go back to
export function confirmSaid(l: UserLayout, r: LayoutReport, old: UserLayout | string | undefined, back: string): string {
  const out: string[] = [];
  if (old !== undefined) {
    const was = typeof old === 'string' ? undefined : old.version ?? undefined;
    const name = typeof old === 'string' ? old : old.name;
    const now = l.version ?? undefined;
    out.push(`替换已有的『${name}』${was !== undefined && now !== undefined ? `${was} → ${now}` : ''}`);
  }
  return out.concat(back.length > 0 ? [back] : [], metaSaid(l), [usedFor(l, r)],
    r.commits.length > 0 ? [`这个布局里有 ${r.commits.length} 个键会直接打出写好的文字：${commitsSaid(r.commits)}`] : [], undone(r), warnings(r)).join('\n');
}

export function infoSaid(l: UserLayout, r: LayoutReport): string {
  return metaSaid(l).concat([usedFor(l, r)],
    r.commits.length > 0 ? [`直接打出写好的文字的键：${commitsSaid(r.commits)}`] : [], undone(r), warnings(r)).join('\n');
}
