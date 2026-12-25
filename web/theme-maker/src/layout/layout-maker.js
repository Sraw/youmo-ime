// youmo-layout-maker: the page never reads or lays out a layout itself: each change goes back through the engine.
(function (root) {
  'use strict';

  const F = root.YoumoForm;
  const M = root.YoumoMaker;
  if (!F || !M) throw new Error('youmo-layout-maker needs youmo-form and youmo-maker loaded first');
  const { escape } = F;

  const ID = /^[a-z0-9]+(-[a-z0-9]+)*$/;

  const BASE_LABEL = {
    qwerty: '26 键', k14: '14 键', k18: '18 键', nine: '九键', luan17: '乱序17', zhuyin: '注音全键盘', 'zhuyin-nine': '注音九键', number: '数字键盘', symbols: '符号面板',
  };
  const FAMILY_LABEL = { letters: '字母', grouped: '字母分组', nine: '九键', luan17: '乱序17', zhuyin: '注音全键盘', 'zhuyin-nine': '注音九键', number: '数字', symbols: '符号' };
  const PAD_LABEL = { full: '123' };
  const ROLE_LABEL = { symbols: '符', back: '返回', numbers: '123' };
  const SLOT_LABEL = {
    'handwriting-pad': '手写区', 'nine-side': '九键左边的符号列', 'handwriting-candidates': '手写候选栏', 'symbol-categories': '符号面板的分类栏', 'symbol-grid': '符号面板的符号格子',
    scroll: '滑动列',
  };
  /** The scroll columns' categories (ScrollDefaults.IDS) as the settings name them. */
  const SCROLL_LABEL = { nine: '九键', 'nine-english': '九键英文', url: '网址', email: '邮箱', number: '数字' };
  const DIRECTIONS = [['vertical', '竖'], ['horizontal', '横']];
  const KEY_LABEL = { backspace: '删除', enter: '回车', lang: '地球键' };
  const BOARD_LABEL = { Number: '数字键盘', Symbol: '符号面板' };
  const APP_BOARD_LABEL = {
    qwerty: '全键盘', k14: '14 键', k18: '18 键', luan17: '乱序17', nine: '九键', zhuyin: '注音全键盘', 'zhuyin-nine': '注音九键', stroke: '笔画', number: '数字键盘', symbols: '符号面板',
    emoji: '表情', emoticon: '颜文字', 'emoji-search': '表情搜索', 'expanded-side': '展开候选', 'number-row': '数字行', 'expanded-bottom': '展开候选底栏',
  };

  // LayoutCheck.KEYS in words: the test holds the table to the engine's list

  const q = (s) => '「' + s + '」';
  // as the app's LayoutTexts.spaced: a space beside a digit or a Latin letter, none beside a Chinese one
  const boardName = (board) => {
    const n = APP_BOARD_LABEL[board] || board;
    return (/^[0-9A-Za-z]/.test(n) ? ' ' : '') + n + (/[0-9A-Za-z]$/.test(n) ? ' ' : '');
  };
  // as the app's LayoutTexts.lacks: [what, items], what the board does without it
  const LACKS = {
    backspace: '没有 ⌫：删不了字，打拼音时打错的字母去不掉（不在打字时可以用工具栏的文本编辑面板删）',
    enter: '没有回车：换不了行，也按不了发送、搜索',
    back: '没有返回键：回字母键盘要收起键盘再点输入框；数字输入框里一直是这块',
    'panel-back': '没有返回键：回字母键盘要收起键盘再点输入框',
    lang: '没有地球键：换输入法要把长按空格设成切换输入法',
    'lang-no-space': '没有地球键：换输入法要把长按空格设成切换输入法；也没有空格，空格长按也用不了',
    space: '没有空格键：打不出空格',
    shift: '没有 Shift：打不出大写',
    'nine-side': '没有九键左列的位置：左列不显示',
    'symbol-categories': '没有符号分类的位置：分类不显示',
    'symbol-grid': '没有符号格子的位置：没有符号可选',
  };
  function lacks([what, items = '']) {
    if (what === 'pad-digits') return '数字输入框里键盘直接是这块，打不出 ' + items;
    return what === 'digits' ? '没有数字键 ' + items
      : what === 'letters' ? '没有字母 ' + items + '（密码框里也用这块键盘）'
        : what === 'zhuyin' ? '没有注音 ' + items + '：打不出来'
        : what === 'luan17' ? '没有发 ' + items + ' 的键：这些键上的音打不出来'
        : LACKS[what] || '少了键：' + [what, items].filter(Boolean).join(' ');
  }


  // the attributes as the form names them; one with no field here is said as written
  const ATTR = {
    width: '宽度', rows: '跨行', label: '显示的字', icon: '图标', a11y: '读屏念', kind: '种类', letters: '分组字母', lean: '落点', send: '点按', height: '行高', indent: '缩进', columns: '列数', name: '名字', family: '种类', 'based-on': '从哪块键盘改来', 'on-split': '分体时',
    shortcut: '按键名', when: '出现条件', list: '类别', direction: '方向', show: '显示几项', author: '作者', version: '版本', license: '许可', description: '说明', 'min-app': '最低 App',
  };
  const attrName = (a) => (Object.hasOwn(ATTR, a) ? q(ATTR[a]) : ' ' + a + '= ');

  // what a value is to be, by the reader's own words for it
  const WANTED = [
    [/^a width \(0–(.*) or fill\)$/, (m) => '要写 0–' + m[1] + ' 的数，或 fill（占满）'],
    [/^a number in (\S+?)\.\.(\S+)$/, (m) => '要写 ' + m[1] + '–' + m[2] + ' 的数'],
    [/^a number in \(0, (.*)\]$/, (m) => '要写大于 0、不超过 ' + m[1] + ' 的数'],
    [/^a number in (.*)$/, (m) => '要写 ' + m[1] + ' 之间的数'],
    [/^a positive whole number$/, () => '要写 1、2、3 这样的整数'],
    [/^true or false$/, () => '要写 true 或 false'],
    [/^(?:one of )?([\w-]+(?:\|[\w-]+)+)$/, (m) => '只能是 ' + m[1].split('|').join('、')],
    [/^a value of .*$/, () => '没有这种取值'],
    [/^an action$/, () => '没有这个动作：打一段文字写 commit:文字，其它见格式说明里的「动作」'],
    [/^an icon name/, () => 'App 没有这个图标'],
    [/^text or one binding/, () => '只能是文字，或者一个 {…} 绑定'],
    [/^a key id/, () => '要 1–32 个字符，不能有空格，不能以 view: 开头'],
    [/^a group's letters/, () => '只能是 a–z 和 ;'],
    [/^a shortcut name$/, () => '要写成「布局 id/键 id」'],
    [/^a version/, () => '要写成 0.6.1 这样'],
    [/^(a board name|a board's id|a name|a fragment's id|a key's preset.*|class names)$/, () => '只能用小写字母、数字和连字符'],
  ];
  const wanted = (what) => {
    for (const [re, say] of WANTED) {
      const m = re.exec(what);
      if (m) return say(m);
    }
    return '这样写 App 不认';
  };

  const TAG = { key: '键', row: '行', gap: '空位', slot: '滑动列这类位置', keyboard: '整块键盘', meta: '信息', defaults: '默认样子', popup: '长按列表', menu: '长按菜单', item: '列表里的一项', variant: '变体', include: 'App 的底行' };
  const tagName = (t) => (Object.hasOwn(TAG, t) ? TAG[t] : '') + '（<' + t + '>）';
  const broken = (what) => ({ message: '源码写坏了：' + what, kind: 'broken' });

  // the reader's, the scene's and the XML parser's English: [what it says, it in Chinese with what to do]. `attr` the
  // attribute to go to, `kind` one mistake told from different places
  const SAID = [
    [/^([\w-]+)="([\s\S]*)" is not (.*)$/, (m) => ({ message: attrName(m[1]).trimStart() + '写成了' + q(m[2]) + '：' + wanted(m[3]), attr: m[1] })],
    [/^([\w-]+)= is required(.*)$/, (m) => ({ message: '少了' + attrName(m[1]) + '，要填上', attr: m[1], kind: 'required' })],
    [/^unknown attribute (.*)=$/, (m) => ({ message: '没有 ' + m[1] + '= 这种写法：App 不认，删掉它' })],
    [/^an icon key needs a11y=/, () => ({ message: '画图标的键要填「读屏念」（看不见屏幕的人靠它知道是什么键）', attr: 'a11y' })],
    [/^letters="(.*)" has more than (\d+) letters$/, (m) => ({ message: '分组字母' + q(m[1]) + '太多：一个键最多 ' + m[2] + ' 个', attr: 'letters' })],
    [/^letters="(.*)" has a letter twice$/, (m) => ({ message: '分组字母' + q(m[1]) + '里有重复的，删掉多的那个', attr: 'letters' })],
    [/^lean= is a group key's/, () => ({ message: '「落点」只有带分组字母的键能设，删掉 lean=' })],
    [/^(list|direction|show)= is a scroll slot's$/, (m) => ({ message: m[1] + '= 只有滑动列能写，删掉它' })],
    [/^preset= is only for/, () => ({ message: '长按列表的 preset= 只能和 from="preset" 一起写' })],
    [/^xmlns= must be (.*)$/, (m) => ({ message: '开头的 <keyboard> 要写 xmlns="' + m[1] + '"' })],
    [/^the root is <(.*)>, not <(.*)>$/, (m) => ({ message: '最外层要是 <' + m[2] + '>，现在是 <' + m[1] + '>：这不是键盘布局' })],
    [/^<(.*)> is not allowed in <(.*)>$/, (m) => ({ message: tagName(m[2]) + '里不能放 <' + m[1] + '>：删掉它' })],
    [/^<(keyboard|fragment)> has no rows$/, () => ({ message: '一行键都没有：至少加一行', kind: 'bare' })],
    [/^<row> has no keys$/, () => ({ message: '这一行是空的：加一个键，或者删掉这一行', kind: 'empty' })],
    [/^<menu> has no items$/, () => ({ message: '长按菜单是空的：删掉 <menu>，或加一项', kind: 'empty' })],
    [/^<popup>: from="list" with no items$/, () => ({ message: '长按列表是空的：填上几个字，或者删掉它', attr: 'popup', kind: 'empty' })],
    [/^<popup>: items are only for from="list"$/, () => ({ message: '自己写的长按列表要写 from="list"', attr: 'popup' })],
    [/^more than (\d+) scroll slots$/, (m) => ({ message: '滑动列太多：一块键盘最多 ' + m[1] + ' 列，删掉多的' })],
    [/^a scroll slot is for .* boards, not (.*)$/, (m) => ({ message: '滑动列不能放在' + (FAMILY_LABEL[m[1]] || m[1]) + '键盘上，删掉它' })],
    [/^a scroll slot cannot be in a row split in halves$/, () => ({ message: '分成两半的行里放不了滑动列：挪到别的行' })],
    [/^a scroll slot goes in a board's own rows/, () => ({ message: '滑动列只能放在自己的行里' })],
    [/^the id "(.*)" is used twice$/, (m) => ({ message: '有两个键的 id 都是' + q(m[1]) + '：把其中一个改成别的，如 ' + m[1] + '-2', kind: 'twice:' + m[1] })],
    [/^two keys "(.*)" shown here$/, (m) => ({ message: '有两个 id 是' + q(m[1]) + '的键会同时出现：给其中一个换个 id，或改它的 when=', kind: 'twice:' + m[1] })],
    [/^key (.*): (.*) is another key's shortcut=, left unnamed$/, (m) => ({ message: '键' + q(m[1]) + '的按键名 ' + m[2] + ' 已经给了别的键：它在 App 里改不了长按和滑动' })],
    [/^<(.*)> given twice$/, (m) => ({ message: tagName(m[1]) + '写了两次，删掉一个' })],
    [/^<(.*)> must come first$/, (m) => ({ message: tagName(m[1]) + '要写在最前面' })],
    [/^pads=/, () => ({ message: 'pads= 不用再写：数字键盘现在只有一种，删掉它' })],
    [/^list=: /, () => ({ message: '这类滑动列已经并进「数字」，App 按「数字」显示', attr: 'list' })],
    [/^when="(.*)": "(.*)" is no condition$/, (m) => ({ message: '出现条件里的' + q(m[2]) + '不认识：对照格式说明里的「条件」改' })],
    [/^an empty when=$/, () => ({ message: '出现条件 when= 是空的：删掉它，键就一直出现' })],
    [/^when=: pad=/, () => ({ message: '这个条件（pad=）现在一直不成立，这个键不会出现' })],
    [/^split-side on a board/, () => ({ message: '分成两半的键盘里不能写 split-side= 条件' })],
    [/does nothing: 0\.6\.0's handwriting/, () => ({ message: '这是旧版手写键盘的写法，现在不起作用，删掉它' })],
    [/^the row is (.*) units wide here, over the (.*) it has$/, (m) => ({ message: '太宽了，放不下：几个键加起来宽 ' + m[1] + '，这一行只有 ' + m[2] + '。把键改窄，或删掉一个', kind: 'wide', over: [Number(m[1]), Number(m[2])] })],
    [/^an item reaches into the room/, () => ({ message: '有键伸进了上面那个跨行的键占的地方：把这一行的键改窄，或把上面那个键的「跨行」改小', kind: 'reach' })],
    [/^an item across rows needs a width/, () => ({ message: '跨行的键宽度不能是「占满」：给它填一个数', attr: 'width', kind: 'fill' })],
    [/^rows="(.*)" but (.*) rows from here$/, (m) => ({ message: '跨 ' + m[1] + ' 行，可是从这里往下只有 ' + m[2] + ' 行：把「跨行」改成 ' + m[2] + '，或在下面加行', attr: 'rows', kind: 'rows' })],
    [/^split="halves" with (\d+) keys here/, (m) => ({ message: '分体时这一行有 ' + m[1] + ' 个键，不是 9 或 10 个，分不成左右两半，只能整行缩小', kind: 'halves' })],
    [/^<include src="(.*)">: no such fragment$/, (m) => ({ message: 'App 没有叫' + q(m[1]) + '的底行，删掉这一段' })],
    [/^no row shows here$/, () => ({ message: '这时一行都不显示：至少留一行不带条件的', kind: 'nothing' })],
    [/^a row with nothing shown here$/, () => ({ message: '这时这一行一个键都不显示：给这一行加一个一直出现的键，或给整行也写上条件', kind: 'nothing' })],
    [/^label (.*) not within its room/, (m) => ({ message: '显示的字' + q(m[1].replace(/^"|"$/g, '')) + '在键上放不下，缩到最小也不够：改短，或把键改宽', attr: 'label', kind: 'room' })],
    [/^(\d+) keys, not 1 to (\d+)$/, (m) => ({ message: '分组键有 ' + m[1] + ' 个，要 1–' + m[2] + ' 个', kind: 'bare' })],
    [/^"(.*)" is not 1 to (\d+) letters$/, (m) => ({ message: q(m[1]) + '要 1–' + m[2] + ' 个字母', attr: 'letters' })],
    [/^"(.*)" is not letters in rows$/, (m) => ({ message: q(m[1]) + '只能是 a–z 和 ;', attr: 'letters' })],
    [/^"(.*)" has a letter twice$/, (m) => ({ message: q(m[1]) + '里有重复的字母', attr: 'letters' })],
    [/^the (file|layout|fragment|scene) could not be (read|built)/, () => ({ message: 'App 读不了这个文件' })],
    [/^the file is over/, () => ({ message: '文件太大' })],
    [/^no root element$/, () => broken('里面没有内容')],
    [/^text after the root element$/, () => broken('</keyboard> 后面多了东西，删掉')],
    [/^<(.*)> not closed$/, (m) => broken('<' + m[1] + '> 没有结束，少了 </' + m[1] + '> 或 />')],
    [/^<\/(.*)> closes <(.*)>$/, (m) => broken('<' + m[2] + '> 没有结束，少了 </' + m[2] + '>，或者 <' + m[2] + '> 写错了名字')],
    [/^'>' expected in <(.*)>$/, (m) => broken('<' + m[1] + ' 后面少了 >')],
    [/^text in <(.*)>: "([\s\S]*)"$/, (m) => broken('<' + m[1] + '> 里多了文字' + q(m[2]) + '，删掉')],
    [/^'=' expected after (.*)$/, (m) => broken(m[1] + ' 后面少了 =')],
    [/^a quoted value expected for (.*)$/, (m) => broken(m[1] + '= 后面的值要放在英文双引号 " 里')],
    [/^the value of (.*) not closed$/, (m) => broken(m[1] + '= 的值少了后一个引号 "')],
    [/^(\S+) given twice$/, (m) => broken(m[1] + '= 写了两次，删掉一个')],
    [/^a space expected between attributes$/, () => broken('两个属性之间要有空格')],
    [/^'<' in a value$/, () => broken('引号里不能直接写 <，要写 &lt;（也可能是前面少了一个引号）')],
    [/^'&' not starting a reference$|^the entity &|^a character reference/, () => broken('& 要写成 &amp;')],
    [/^'--' inside a comment$|^a comment not closed$/, () => broken('注释 <!-- … --> 没写对')],
    [/not closed$|expected|not allowed|nested over|an element with a prefix/, () => broken('这里的写法不对')],
  ];

  /** The engine's own words [raw] in Chinese: `{message, attr?, kind?}`; words not known here kept after a Chinese lead. */
  function said(raw) {
    const m = /^<([\w-]+)>: /.exec(raw);
    const text = m && !/^<popup>: (from="list" with|items)/.test(raw) ? raw.slice(m[0].length) : raw;
    for (const [re, say] of SAID) {
      const hit = re.exec(text);
      if (hit) return say(hit);
    }
    return { message: 'App 读不懂这里：' + raw };
  }

  const TYPED = { pinyin: '拼音', shuangpin: '双拼', 'shuangpin(Xiaohe)': '小鹤双拼', 'shuangpin(MS)': '微软双拼', english: '英文', table: '五笔', 'table(star)': '仓颉' };
  const PLACE = { turned: '横着', compact: '紧凑', split: '分体', 'no-lang-key': '没有地球键', composing: '正在打字' };
  /** Where the checker drew it (`360dp turned compact`, `360dp shuangpin(MS) field=url`), in words; '' for a phone upright, nothing else said. */
  function whereWords(where) {
    const out = [];
    for (const [i, w] of where.split(' ').entries()) {
      const dp = /^(\d+)dp$/.exec(w);
      if (dp && !i) { if (dp[1] !== '360') out.push(dp[1] + ' 宽的屏幕'); } else if (dp) out.push('键盘很矮');
      else if (w === 'field=url') out.push('网址框');
      else if (w === 'field=email') out.push('邮箱框');
      else if (w === 'field=text' || w.startsWith('pad=')) continue;
      else out.push(PLACE[w] || TYPED[w] || w);
    }
    return out.join('、');
  }
  const inPlace = (where) => (whereWords(where) ? whereWords(where) + '时，' : '');

  const TABLES = { 'engine-wubi': '五笔', 'engine-wubipinyin': '五笔拼音', 'engine-cangjie': '仓颉', 'engine-ziranma': '自然码', 'engine-erbi': '二笔' };
  const keysOf = (lacks) => [...lacks].map((c) => c.toUpperCase()).join('、');

  const WORDS = {
    read: ([msg]) => said(msg).message,
    newer: ([v]) => '需要幽默输入法 ' + v + ' 或更新（min-app）',
    'id-length': ([id, max]) => 'id' + q(id) + '太长：最多 ' + max + ' 个字符',
    'id-built-in': ([id]) => 'id' + q(id) + '和 App 自带的键盘或片段重名，换一个',
    'id-prefix': ([id]) => 'id' + q(id) + '是 App 按键名的前缀，换一个',
    'name-length': ([, max]) => '名字（name）要 1–' + max + ' 个字符',
    family: ([v]) => 'family' + q(v) + '不认：只能是 letters、grouped、nine、luan17、zhuyin、zhuyin-nine、number、symbols',
    'based-on': ([v]) => (v ? 'based-on' + q(v) + '不认：只能是 qwerty、k14、k18、nine、luan17、zhuyin、zhuyin-nine、number、symbols' : '缺 based-on：从哪块内置键盘改来'),
    'too-big': ([bytes, max]) => '文件 ' + bytes + ' 字节，超过 ' + Math.round(max / 1024) + ' KB',
    'too-many-keys': ([n, max]) => '键太多：' + n + ' 个，最多 ' + max,
    'commit-long': ([max]) => '点按打出的文字太长：一个最多 ' + max + ' 个字符',
    'too-many-commits': ([n, max]) => '打出一段文字的动作太多：' + n + ' 个，最多 ' + max,
    'label-long': ([key, max]) => '键' + q(key) + '显示的字太长：最多 ' + max + ' 个字符',
    include: ([src]) => 'App 没有叫' + q(src) + '的片段（include 只能引用 App 自带的）',
    'layout-target': ([action]) => q(action) + '切换到的面板 App 没有',
    base: ([board]) => '从哪块键盘改来：App 没有' + (APP_BOARD_LABEL[board] || board),
    scene: ([where, msg]) => inPlace(where) + said(msg).message,
    blank: ([key, where]) => '键' + q(key) + inPlace(where) + '什么都不显示：给它填「显示的字」，或选一个图标',
    'name-no-slash': ([name]) => '按键名' + q(name) + '不是 App 的：新键的名字写成「布局 id/键 id」',
    'name-prefix': ([name]) => '按键名' + q(name) + '用了 App 的前缀，App 却没有这个键',
    lacks: (args) => lacks(args),
    groups: ([why]) => '字母分组不对：' + said(why).message,
    'hidden-chars': ([field]) => field + '里有看不见的字符（控制字符、方向字符、零宽字符或换行）',
    command: ([key, action]) => '键' + q(key) + '的 ' + action + ' 是命令：字母键和空格只能用原来那块键盘同一个键上有的命令',
    'no-way': (boards) => '没有键能切到' + boards.map((b) => BOARD_LABEL[b] || b).join('、'),
    narrow: ([key]) => '键' + q(key) + '很窄，可能不好按',
    commits: ([n]) => n + ' 个键点按打出写死的文字（导入时 App 会列给用户看）',
    'theme-blank': ([where]) => '预览主题下这个键什么都不显示：' + where,
    unnamed: ([key]) => '键' + q(key) + '没有按键名（shortcut=）：用户在 App 里改不了它的长按、上下滑',
    gestures: ([n]) => '长按和滑动请在 App 里设：' + n + ' 个键上写的不起作用',
    'held-letters': ([key, board]) => key + ' 是' + boardName(board) + '的键，长按跟它走，不按这里写的字母；要用这些字母，给它起个自己的键名',
    'held-popups': ([board]) => '这里写的 popups= 不起作用，跟' + boardName(board) + '一样',
    'gap-look': () => '空位（gap）的 look=、class= 不起作用',
    'backspace-top': () => 'backspace-top 只在展开候选右边那一列成立，这块键盘上一直不成立',
    'expanded-bottom': () => 'filter-… 开关和 action:filter-… 只在展开候选底栏起作用，这块键盘上没用',
    'table-none': ([lacks]) => '缺 ' + keysOf(lacks) + ' 键，码表不能用；拼音、双拼、英文能用',
    'table-some': ([im, lacks]) => '缺 ' + keysOf(lacks) + ' 键，' + (TABLES[im] || im) + '不能用，还用全键盘',
    'row-wide': ([units, room]) => '这一行的键加起来宽 ' + units + '，整行只有 ' + room + '：App 按比例压窄到放得下',
    // the one pad, every number field's
    'pad-lacks': ([, keys]) => '数字键盘缺 ' + keys + '：数字框里打不出来（比如金额的负号、小数点）',
    'pad-letters': ([key]) => '键' + q(key) + '打出的是字母：数字输入框多半不收字母',
    'bottom-left': ([want]) => '左下角通常是 ' + want.split(' ').map((r) => ROLE_LABEL[r] || r).join('、') + '（和 App 自带的一样）',
    'split-scaled': ([n, where]) => inPlace(where) + '分体时这一行有 ' + n + ' 个键，不是 9 或 10 个，分不成左右两半，只能整行缩小',
    'scroll-tight': () => '滑动列太挤：一项不到 20 dp，减少 show= 或加宽',
  };

  function words(f) {
    const say = WORDS[f.key];
    return say ? say(Array.from(f.args || [])) : f.key + (f.args && f.args.length ? '：' + Array.from(f.args).join(' ') : '');
  }

  // the attribute a finding is of, where its words alone do not say
  const OF = {
    'id-length': 'id', 'id-built-in': 'id', 'id-prefix': 'id', 'name-length': 'name', family: 'family', 'based-on': 'based-on', 'label-long': 'label', blank: 'label', 'theme-blank': 'label',
    narrow: 'width', 'scroll-tight': 'show', 'pad-letters': 'send', 'layout-target': 'send', 'held-letters': 'letters',
  };
  const RAW = { read: (a) => a[0], scene: (a) => a[1], groups: (a) => a[0] };

  const columnsOf = (k) => parseFloat(Object.fromEntries(k.attrs).columns) || 10;

  function problemOf(level, f) {
    const args = Array.from(f.args || []);
    const raw = Object.hasOwn(RAW, f.key) ? said(RAW[f.key](args)) : f.key === 'row-wide' ? { kind: 'wide', over: args.map(Number) } : {};
    const p = { level, line: f.line || 0, message: words(f), key: f.key };
    const attr = raw.attr || OF[f.key];
    if (attr) p.attr = attr;
    if (raw.kind || f.key === 'split-scaled') p.kind = raw.kind || 'halves';
    if (raw.over) p.over = raw.over;
    if (f.key === 'lacks' || f.key === 'no-way' || f.key === 'pad-lacks') p.add = f.key === 'pad-lacks' ? 'digits' : args[0];
    return p;
  }

  function findings(report, xml) {
    const k = xml ? keyboardOf(xml) : null;
    return single([...(report.errors || []).map((f) => problemOf('error', f)), ...(report.warnings || []).map((f) => problemOf('warning', f))], k ? columnsOf(k) : 10);
  }

  /**
   * [list] with one mistake said once: not again for each screen it fails on, nor what only follows from another (a row
   * or list empty because what is in it does not read; a row of [columns] too wide only for the key come down from above).
   */
  function single(list, columns = 10) {
    const errors = list.filter((p) => p.level === 'error');
    const seen = new Set();
    return list.filter((p) => {
      if (p.kind === 'bare' && errors.some((e) => e.line > p.line && e.kind !== 'bare')) return false;
      if (p.kind === 'empty' && errors.some((e) => e !== p && e.kind !== 'empty' && e.line >= p.line && e.line <= p.line + 3)) return false;
      if (p.kind === 'required' && errors.some((e) => e !== p && e.line === p.line && e.attr === p.attr && e.kind !== 'required')) return false;
      if (p.kind === 'wide' && p.over[0] <= columns && errors.some((e) => e.kind === 'rows' && e.line < p.line)) return false;
      if (p.kind === 'halves' && list.some((e) => e.kind === 'wide' && e.line === p.line)) return false;
      const key = p.line + '|' + (p.kind ? p.kind + '|' + (p.attr || '') : p.message);
      return !seen.has(key) && seen.add(key);
    });
  }

  const keyboardOf = (xml) => F.elements(xml, 'keyboard')[0] || null;

  function info(xml) {
    const k = keyboardOf(xml);
    if (!k) return null;
    const a = Object.fromEntries(k.attrs);
    const m = F.elements(xml, 'meta')[0];
    return { id: a.id ?? null, name: a.name ?? null, family: a.family ?? null, basedOn: a['based-on'] ?? null, meta: m ? Object.fromEntries(m.attrs) : {} };
  }

  // ' escaped too, so no reader takes part of the value for a quote
  const attrValue = (v) => escape(v).replace(/'/g, '&apos;');

  // [tag] with attribute [name] [value] (null: gone): changed in place, else added at its end. Its attributes gone
  // through one by one, each value whole: a name="a based-on='x'" is a name, never a based-on (a pattern looked for
  // anywhere in the tag found the one inside the value and wrote over it)
  function withAttr(tag, name, value) {
    for (const m of tag.matchAll(/(\s+)([\w:.-]+)\s*=\s*("[^"]*"|'[^']*')/g)) {
      if (m[2] !== name) continue;
      const rest = tag.slice(m.index + m[0].length);
      return tag.slice(0, m.index) + (value == null ? '' : m[1] + name + '="' + attrValue(value) + '"') + rest;
    }
    if (value == null) return tag;
    return tag.replace(/\s*(\/?>)$/, (all, close) => ' ' + name + '="' + attrValue(value) + '"' + close);
  }

  /** [xml] with its <keyboard>'s [name] [value] (null: taken out); as it was where there is no <keyboard>. */
  function setKeyboard(xml, name, value) {
    const k = keyboardOf(xml);
    if (!k) return xml;
    return xml.slice(0, k.start) + withAttr(k.tag, name, value) + xml.slice(k.start + k.tag.length);
  }

  /**
   * [xml] with <meta>'s [name] [value] (null or empty: taken out): a <meta/> made first in <keyboard> where there is
   * none (LayoutWriter puts it there), one left with nothing taken out.
   */
  function setMeta(xml, name, value) {
    if (value === '') value = null;
    let m = F.elements(xml, 'meta')[0];
    if (!m) {
      if (value == null) return xml;
      const k = keyboardOf(xml);
      if (!k || /\/>$/.test(k.tag)) return xml;
      const at = k.start + k.tag.length;
      xml = xml.slice(0, at) + '\n  <meta/>' + xml.slice(at);
      m = F.elements(xml, 'meta')[0];
    }
    const tag = withAttr(m.tag, name, value);
    if (/^<meta\s*\/>$/.test(tag)) {
      // the line it was on goes with it
      const before = xml.slice(0, m.start).replace(/\n[ \t]*$/, '');
      return before + xml.slice(m.end);
    }
    return xml.slice(0, m.start) + tag + xml.slice(m.start + m.tag.length);
  }

  // ime= as the app sets it: the nine keys tell pinyin from 英文, the others a table and 双拼 with a ; key from the rest
  const IME_WORD = { pinyin: '拼音、英文或不用 ; 键的双拼', shuangpin: '用 ; 键的双拼（如微软）', table: '五笔、仓颉这类码表' };
  const IME_WORD_NINE = { pinyin: '拼音', english: '英文' };
  const FIELD_WORD = { text: '普通输入框', url: '网址框', email: '邮箱框', number: '数字框', phone: '电话框', date: '日期框', password: '密码框' };
  // a condition's flag: [where it holds, where it does not]
  const FLAG_WORD = {
    table: ['用五笔、仓颉这类码表时', '不用码表时'], roots: ['键上显示字根时', '键上不显示字根时'], compact: ['键盘变紧凑时', '键盘不紧凑时'], landscape: ['手机横着时', '手机竖着时'],
    split: ['键盘分体时', '键盘不分体时'], floating: ['键盘悬浮时', '键盘不悬浮时'], 'one-handed': ['单手模式时', '不是单手模式时'], voice: ['能语音输入时', '不能语音输入时'],
    'hold-voice': ['开了按住说话时', '没开按住说话时'], 'lang-key': ['开了切换键（地球）时', '没开切换键（地球）时'], composing: ['正在打字、还没选字时', '没在打字时'],
    'looking-up': ['正在用拼音反查时', '没在反查时'], 'table-lookup': ['码表能用拼音反查时', '码表不能反查时'], shifted: ['按了 ⇧ 时', '没按 ⇧ 时'], 'caps-lock': ['大写锁定时', '没有大写锁定时'],
  };
  const VALUE_WORD = {
    field: (v) => '在' + v.map((x) => (Object.hasOwn(FIELD_WORD, x) ? FIELD_WORD[x] : x)).join('或') + '里',
    'scheme-types': (v) => '双拼方案要用 ' + v.map((x) => (x === 'semicolon' ? ';' : x)).join('、') + ' 键',
    table: (v) => '码表是 ' + v.join(' 或 '), 'table-extra': (v) => '码表要用 ' + v.map((x) => ({ star: '*', semicolon: ';' })[x] || x).join('、') + ' 键',
    action: (v) => '回车键是 ' + v.join(' 或 '), 'split-side': (v) => '在分体的' + v.map((x) => ({ left: '左', right: '右' })[x] || x).join('、') + '半边', pad: (v) => '数字键盘是 ' + v.join(' 或 '),
  };
  /** A when= in words: when the key of a [family] board is there. */
  function whenWords(when, family = null) {
    const imes = M.NINE.includes(family) ? IME_WORD_NINE : IME_WORD;
    const term = (t) => {
      const no = t.startsWith('!');
      const [name, value] = (no ? t.slice(1) : t).split('=');
      if (name === 'ime' && value) {
        const known = value.split('|').filter((x) => Object.hasOwn(imes, x));
        if (known.length) return (no ? '除了' : '') + '输入法是' + known.map((x) => imes[x]).join('或') + '时';
      }
      if ((name === 'ime' && value) || name === 'scheme') return no ? '任何时候（App 现在不分 ' + t.slice(1) + '）' : '哪个时候都不出现（App 现在不分 ' + t + '）';
      if (value != null && Object.hasOwn(VALUE_WORD, name)) return (no ? '除了' : '') + VALUE_WORD[name](value.split('|')) + '时';
      return Object.hasOwn(FLAG_WORD, name) ? FLAG_WORD[name][no ? 1 : 0] : (no ? '不满足 ' : '满足 ') + t.replace(/^!/, '') + ' 时';
    };
    return when.split(',').map((g) => g.trim().split(/\s+/).filter(Boolean).map(term).join('，并且')).filter(Boolean).join('；或者');
  }

  /** [xml] under another id, its own keys' names (`<id>/…`) with it. */
  function setId(xml, id) {
    const was = (info(xml) || {}).id;
    const out = was ? xml.split(' shortcut="' + was + '/').join(' shortcut="' + id + '/') : xml;
    return setKeyboard(out, 'id', id);
  }

  // ---- 新建 ----

  /**
   * What is wrong with [id] as a new layout's (§2.2), null for nothing: its form, its length, the app's boards and
   * fragments and key-name prefixes ([format]: the engine's layoutFormat, its `builtIn` the ids the checker refuses).
   * The checker says the same of a file; this is the 新建 dialog's, before there is one.
   */
  function idProblem(id, format) {
    if (!ID.test(id)) return 'id 只能用小写字母、数字和连字符（如 my-k17）';
    if (id.length > format.limits.id) return 'id 最多 ' + format.limits.id + ' 个字符';
    if (format.builtIn.includes(id)) return 'App 自带的键盘或片段叫 ' + id + '，换一个';
    if (format.prefixes.includes(id)) return id + ' 是 App 按键名的前缀，换一个';
    return null;
  }
  function nameProblem(name, format) {
    const n = name.trim();
    return n.length && n.length <= format.limits.name ? null : '名字要 1–' + format.limits.name + ' 个字符';
  }

  /**
   * The id and name a layout from [base] (or an example, `{id, label}`) is offered first, each within [format]'s limits
   * (an example's long id cut, no hyphen left at its end). [tag]: put at the id's end, so that two made from one base
   * are two in the app, not one updated.
   */
  function suggested(base, format, tag = '') {
    const end = tag ? '-' + tag : '';
    const cut = (id) => (id.slice(0, format.limits.id - end.length).replace(/-+$/, '') + end);
    if (base === 'blank') return { id: cut('my-layout'), name: '我的键盘' };
    const from = typeof base === 'string' ? { id: base, label: BASE_LABEL[base] } : base;
    return {
      id: cut('my-' + from.id),
      // 「我的 26 键」, 「我的九键」
      name: ('我的' + (/^[\x21-\x7e]/.test(from.label) ? ' ' : '') + from.label).slice(0, format.limits.name),
    };
  }

  const GESTURES = ['long-press', 'swipe-up', 'swipe-down', 'double-tap'];

  /** [xml] without what a layout no longer says of its keys: long presses, swipes, double taps, their lists, and corners (but 双拼's finals). */
  function withoutGestures(xml) {
    let out = xml;
    for (const name of ['key', 'variant', 'defaults', 'row']) {
      for (const e of F.elements(out, name).reverse()) {
        const alt = Object.fromEntries(e.attrs).alt;
        const tag = [...GESTURES, ...(alt != null && !alt.startsWith('{sp-hint:') ? ['alt'] : [])].reduce((t, g) => withAttr(t, g, null), e.tag);
        let text = tag + out.slice(e.start + e.tag.length, e.end);
        if (name === 'key') {
          for (const list of ['popup', 'menu']) for (const l of F.elements(text, list).reverse()) text = text.slice(0, l.start).trimEnd() + text.slice(l.end);
          // a key left with nothing inside closes itself
          if (!tag.endsWith('/>') && !text.slice(tag.length, -'</key>'.length).trim()) text = tag.replace(/>$/, '/>');
        }
        out = out.slice(0, e.start) + text + out.slice(e.end);
      }
    }
    return out;
  }

  /**
   * A new layout from the app's board [base] (§12.4 从内置键盘开始): the board as LayoutWriter writes it (its includes
   * kept: the app's bottom row followed when it changes), under [id] and [name], `based-on` [base]. Its family the board's.
   */
  function fromBuiltin(E, base, id, name) {
    if (base === 'blank') {
      const empty = '<?xml version="1.0" encoding="UTF-8"?>\n<keyboard xmlns="https://youmo-ime/layout/1" id="" name="" family="letters" on-split="split" based-on="qwerty">\n'
        + '  <defaults kind="letter" text-size="23"/>\n  <row>\n    <gap/>\n  </row>\n</keyboard>\n';
      return setKeyboard(setKeyboard(empty, 'id', id), 'name', name.trim());
    }
    const l = E.layout(base);
    if (!l) throw new Error('no built-in layout ' + base);
    let xml = withoutGestures(E.writeLayout(l));
    xml = setKeyboard(xml, 'id', id);
    xml = setKeyboard(xml, 'name', name.trim());
    xml = setKeyboard(xml, 'based-on', base);
    // the app's 乱序17 is a letters board; one made from it is of its own family, 双拼's under 乱序17
    if (base === 'luan17') xml = setKeyboard(xml, 'family', 'luan17');
    return xml;
  }

  /**
   * A new layout from an example (§12.4 从示例开始; [example]: `{id, xml}` of examples/layouts/) under [id] and [name]: the
   * example as LayoutWriter writes it (its notes gone), its `<meta>` gone (the author's and the version are the example's,
   * not the new layout's), its own keys' names (`<example id>/<key>`, §9) the new id's.
   */
  function fromExample(E, example, id, name) {
    const r = E.readOwnLayout(example.xml);
    if (!r.ok) throw new Error('example ' + example.id + ' unread');
    let xml = withoutGestures(E.writeLayout(r.layout));
    const meta = F.elements(xml, 'meta')[0];
    if (meta) xml = xml.slice(0, meta.start).replace(/\n[ \t]*$/, '') + xml.slice(meta.end);
    return setKeyboard(setId(xml, id), 'name', name.trim());
  }

  // ---- 打开、保存 ----

  /** A file's bytes as a layout's text (M.layoutText, the theme maker's opener too), one with a `<keyboard>`. */
  function openText(bytes, max, size = bytes.length) {
    const text = M.layoutText(bytes, max, size);
    if (!keyboardOf(text)) throw new Error('不是布局文件：没有 <keyboard>');
    return text;
  }

  /** A layout's file name: its name (what the file system refuses taken out), `.layout`. */
  function fileName(xml) {
    const i = info(xml);
    const base = ((i && (i.name || i.id)) || 'layout').replace(/[\\/:*?"<>|\u0000-\u001f]/g, '_').trim() || 'layout';
    return base + '.layout';
  }

  /**
   * What 保存 does with [xml] (§12.4): checked as the app checks an import, for [version]; `{errors, warnings, xml}`,
   * [xml] with `min-app` the checker worked out (the newest feature it uses), errors meaning not saved. The text with
   * min-app written is checked again and given only where it passes: what is downloaded is what was checked. [theme]:
   * the preview's, for the keys it leaves blank.
   */
  function saveCheck(E, xml, version, theme) {
    const said = (report, of, prefix = '') => {
      const all = findings(report, of).map((p) => Object.assign(p, { message: prefix + p.message }));
      return { errors: all.filter((p) => p.level === 'error'), warnings: all.filter((p) => p.level === 'warning') };
    };
    const report = E.checkLayout(xml, version, theme || null);
    const { errors, warnings } = said(report, xml);
    if (errors.length) return { errors, warnings, xml };
    let out = setMeta(xml, 'min-app', report.minApp);
    if (out === xml) return { errors, warnings, xml };
    let checked = E.checkLayout(out, version, theme || null);
    // the words written can themselves take the file past what an older app reads
    if (!checked.errors.length && checked.minApp !== report.minApp) {
      out = setMeta(out, 'min-app', checked.minApp);
      checked = E.checkLayout(out, version, theme || null);
    }
    const again = said(checked, out, '写进 min-app 以后：');
    return again.errors.length ? { errors: again.errors, warnings: again.warnings, xml } : { errors, warnings, xml: out };
  }

  // ---- the preview's environment (§12.2 环境栏) ----

  // what each scheme has on a key, `{sp-keys:}`'s: board's test (scheme_page.rs) holds it to the engine
  const SP_KEYS = {
    Ziranma: 'b ou|c iao|d iang uang|f en|g eng|h ang|i ch|j an|k ao|l ai|m ian|n in|o uo|p un|q iu|r er uan|s iong ong|t ue|u sh|v zh ui|w ia ua|x ie|y ing uai|z ei',
    MS: 'b ou|c iao|d iang uang|f en|g eng|h ang|i ch|j an|k ao|l ai|m ian|n in|o uo|p un|q iu|r er uan|s iong ong|t ue|u sh|v zh ui üe|w ia ua|x ie|y uai ü|z ei|; ing',
    Xiaohe: 'b in|c ao|d ai|f en|g eng|h ang|i ch|j an|k ing uai|l iang uang|m ian|n iao|o uo|p ie|q iu|r uan|s iong ong|t ue|u sh|v zh ui|w ei|x ia ua|y un|z ou',
    Shoudao: 'b üe|c in|d ao|e sh|f eng|g ing uai|h iong ong|i ch|j an|k en ia|l ai ue|m ei|n ian|o uo|p iao|q iu|r ie|s ou|t uan|v zh ui|w ua|x iang uang|y ang|z un',
    Luan17: 'b ao iong|c ch iang ui|d u|f c iu ou|g ei un|h p a ia ua|j k i|l ai ue|m s ie uo|n r an|q ian uang|s sh en in|t er ong|w z e|x o uai uan ü|y eng ing|z zh ang iao',
    ABC: 'a zh|b ou|c in uai|d ia ua|e ch|f en|g eng|h ang|j an|k ao|l ai|m ue ui|n un|o uo|p uan|q ei|r er iu|s iong ong|t iang uang|v sh|w ian|x ie|y ing|z iao',
    PinyinJiajia: 'b ia ua|c uan|d ao|f an|g ang|h iang uang|i sh|j ian|k iao|l in|m ie|n iu|o uo|p ou|q er ing|r en|s ai|t eng|u ch|v zh ui|w ei|x uai ue|y iong ong|z un',
    Ziguang: 'a ch|b iao|d ie|f ian|g iang uang|h iong ong|i sh|j er iu|k ei|l uan|m un|n ue ui|o uo|p ai|q ao|r an|s ang|t eng|u zh|w en|x ia ua|y in uai|z ou|; ing',
    'GB Standard': 'b ei|c ao|d ian|f an|g ang|h eng|i ch|j ing|k ai|l er in|m iao|n iang uang|o uo|p ou|q ia ua|r en|s iong ong|t ie|u sh|v zh ui|w uan|x ue|y iu uai|z un',
    Zhongwenzhixing: 'b ia ua|c uan|d ao|f an|g ang|h iang uang|i sh|j ian|k iao|l in|m ie|n iu|o uo|p ou|q er ing|r en|s ai|t eng|u ch|v zh ui|w ei|x uai ue|y iong ong|z un',
    Sogou: 'b ou|c iao|d iang uang|f en|g eng|h ang|i ch|j an|k ao|l ai|m ian|n in|o uo|p un|q iu|r er uan|s iong ong|t ue|u sh|v zh ui|w ia ua|x ie|y uai ü|z ei|; ing',
  };
  const shuangpin = (id, label, scheme, input = {}) => ({
    id, label: '双拼（' + label + '）', input: { ime: 'shuangpin', scheme, ...input },
    texts: Object.fromEntries((SP_KEYS[scheme] || '').split('|').map((k) => ['sp-hint:' + k[0], k.slice(2)])),
  });
  const SEMICOLON = { schemeTypes: ['semicolon'] };

  /** The input methods offered: each as the engine's Input (`{case:}`, `scheme=`, `scheme-types=`), LayoutCheck's set. */
  const IMES = [
    { id: 'pinyin', label: '拼音', input: { ime: 'pinyin' } },
    shuangpin('shuangpin', '自然码', 'Ziranma'),
    shuangpin('shuangpin-xiaohe', '小鹤', 'Xiaohe'),
    shuangpin('shuangpin-ms', '微软', 'MS', SEMICOLON),
    shuangpin('shuangpin-shoudao', '首道', 'Shoudao'),
    shuangpin('luan17', '乱序17', 'Luan17'),
    shuangpin('shuangpin-abc', '智能ABC', 'ABC'),
    shuangpin('shuangpin-pinyinjiajia', '拼音加加', 'PinyinJiajia'),
    shuangpin('shuangpin-ziguang', '紫光', 'Ziguang', SEMICOLON),
    shuangpin('shuangpin-gb-standard', '国标', 'GB Standard'),
    shuangpin('shuangpin-zhongwenzhixing', '中文之星', 'Zhongwenzhixing'),
    shuangpin('shuangpin-sogou', '搜狗', 'Sogou', SEMICOLON),
    { id: 'zhuyin', label: '注音', input: { ime: 'pinyin' } },
    { id: 'english', label: '英文', input: { ime: 'english' } },
    // as the app sets a table's keyboard up: 五笔 no key of its own, 仓颉 its roots and *, 二笔 its ;
    { id: 'wubi', label: '五笔', input: { ime: 'table', table: 'table' } },
    { id: 'wubipinyin', label: '五笔拼音', input: { ime: 'table', table: 'table' } },
    { id: 'cangjie', label: '仓颉', input: { ime: 'table', table: 'table', tableLookUp: true, tableExtra: 'star', roots: true }, roots: '日月金木水火土竹戈十大中一弓人心手口尸廿山女田難卜' },
    { id: 'erbi', label: '二笔', input: { ime: 'table', table: 'table', tableLookUp: true, tableExtra: 'semicolon' } },
    { id: 'ziranma', label: '自然码（形码）', input: { ime: 'table', table: 'table', tableLookUp: true } },
  ];
  /** The fields a letters board is previewed in (LayoutCheck's and a number field's, a phone's and a date's alike); a number board's is the number field. */
  const FIELDS = [['text', '普通'], ['url', '网址'], ['email', '邮箱'], ['number', '数字（含电话、日期）']];
  const SHIFTS = [['none', '关'], ['once', '一次'], ['lock', '锁定']];
  const FORMS = [['normal', '普通'], ['compact', '紧凑'], ['floating', '悬浮'], ['left', '单手（左）'], ['right', '单手（右）'], ['split', '分体']];
  /** Where the up and down swipes' marks go (EnvJson.AT): '' the app's default. */
  const AT = [['', '默认'], ['top-right', '右上'], ['bottom-right', '右下'], ['top-left', '左上'], ['bottom-left', '左下'], ['top', '顶部'], ['bottom', '底部'], ['none', '不显示']];

  const ENV = {
    device: 'oneplus-6t', w: 1080, h: 2340, density: 2.625, turned: false, form: 'normal', ime: 'pinyin', shift: 'none',
    field: 'text', upAt: '', downAt: '', theme: 'material', dark: false, composing: false,
  };

  /**
   * A draft's environment [kept] as the bar offers it: each choice one of the bar's (the device's size its own, the
   * theme one of [themes]), else the default's: a draft of another page, or another app's
   * themes, still draws.
   */
  function restoreEnv(kept, themes) {
    const k = kept && typeof kept === 'object' ? kept : {};
    const e = Object.assign({}, ENV);
    const dev = M.DEVICES.find((d) => d.id === k.device);
    if (dev) Object.assign(e, { device: dev.id, w: dev.w, h: dev.h, density: dev.density });
    const one = (key, list) => { if (list.includes(k[key])) e[key] = k[key]; };
    const first = (list) => list.map((x) => x[0]);
    one('form', first(FORMS));
    one('ime', IMES.map((x) => x.id));
    one('shift', first(SHIFTS));
    one('field', first(FIELDS));
    one('upAt', first(AT));
    one('downAt', first(AT));
    one('theme', themes);
    for (const key of ['turned', 'dark', 'composing']) if (typeof k[key] === 'boolean') e[key] = k[key];
    return e;
  }

  /**
   * The window [e] is drawn in: its width across in dp, 横屏 or not as the app has it (ScreenShape: turned, or 600 dp
   * wide), and the keyboard's px. Held as it is shown, never a 横屏 the device would not lay out (§12.2).
   */
  function shape(E, e) {
    const s = M.shape(E, { w: e.w, h: e.h, density: e.density, landscape: !!e.turned });
    return { widthDp: Math.round(s.width / e.density), landscape: s.landscape, width: s.width, height: s.height };
  }

  /**
   * [e] as the engine's EnvJson for a layout of [family] ([layout]: what readOwnLayout gave, for its default marks):
   * the window's shape, the form, the input method and field (a number board: the field a number's, its one pad),
   * Chinese punctuation but for English (as on a new install), the marks a new install has with [e]'s places for them.
   */
  function envJson(E, e, family, layout) {
    const s = shape(E, e);
    const out = { width: s.width, height: s.height, density: e.density };
    if (s.landscape) out.landscape = true;
    if (e.dark) out.dark = true;
    if (e.shift && e.shift !== 'none') out.shift = e.shift;
    if (e.form === 'compact') out.compact = true;
    else if (e.form === 'floating') out.floating = 1;
    else if (e.form === 'left' || e.form === 'right') out.oneHanded = e.form;
    else if (e.form === 'split') out.split = true;
    const chosen = IMES.find((x) => x.id === e.ime) || IMES[0];
    const ime = chosen.input;
    const input = Object.assign({}, ime);
    input.ime = M.toldIme(ime, family);
    delete input.scheme;
    if (e.composing && ime.ime !== 'english') input.composing = true;
    if (family === 'number') Object.assign(input, { field: 'number', pad: 'full' });
    else if (e.field && e.field !== 'text') input.field = e.field;
    out.input = input;
    const punctuation = ime.ime === 'english' ? null : M.ZH_PUNCTUATION;
    if (punctuation) out.texts = { punctuation };
    if (chosen.texts) out.texts.other = chosen.texts;
    if (chosen.roots) out.texts.other = Object.fromEntries([...chosen.roots].map((r, n) => ['root:' + String.fromCharCode(97 + n), r]));
    let marks = null;
    try {
      marks = layout ? E.defaultMarks(layout, punctuation) : null;
    } catch (err) {
      // a layout the engine gives no marks: drawn without them
    }
    if (marks || e.upAt || e.downAt) {
      out.marks = Object.assign({}, marks || {});
      if (e.upAt) out.marks.upAt = e.upAt;
      if (e.downAt) out.marks.downAt = e.downAt;
    }
    return out;
  }

  /**
   * [xml] checked and drawn: `{problems, info, layout, scene, report}`. The problems the checker's (every scene the app
   * shows it in), the reader's own warnings, then what the preview's own environment [e] adds (said as the
   * environment's: the checker's scenes are the app's, this one only the bar's); the scene drawn by [theme] where the
   * engine reads the layout at all, even with the checker's errors (a wrong id still draws). A text past the app's
   * size (the checker's too-big, §13) is neither read nor drawn: that one error is all. [version]: the app's the file
   * is held to.
   */
  function check(E, xml, e, theme, measurer, version) {
    try {
      return checked(E, xml, e, theme, measurer, version);
    } catch (err) {
      return { problems: [{ level: 'error', line: 0, message: '引擎出错：' + (err && err.message ? err.message : err) }], info: info(xml), layout: null, scene: null, report: null };
    }
  }
  // the last text's report and reading: a change of the environment draws again without checking again (the
  // checker builds every scene the app shows a layout in, a tenth of a second and more)
  let read = { E: null, xml: null, version: null, theme: null, report: null, r: null };
  function checked(E, xml, e, theme, measurer, version) {
    if (read.E !== E || read.xml !== xml || read.version !== version || read.theme !== (theme || null)) {
      const report = E.checkLayout(xml, version, theme || null);
      const big = (report.errors || []).find((f) => f.key === 'too-big');
      read = { E, xml, version, theme: theme || null, report: big ? { errors: [big], warnings: [] } : report, r: big ? null : E.readOwnLayout(xml) };
    }
    const { report, r } = read;
    const problems = findings(report, xml);
    const out = { problems, info: info(xml), layout: r && r.ok ? r.layout : null, scene: null, report };
    if (!r) return out;
    if (!r.ok) {
      // the checker said why (read, include): its own words where it did not
      if (!problems.some((p) => p.level === 'error')) for (const p of r.problems) problems.push({ level: 'error', line: p.line || 0, ...said(p.message) });
      return out;
    }
    // what the reader let pass but says (another key's shortcut=, an attribute that does nothing): the checker does not
    for (const p of r.warnings || []) problems.push({ level: 'warning', line: p.line || 0, ...said(p.message) });
    if (!theme) return out;
    const s = E.buildScene(r.layout, theme, envJson(E, e, r.layout.family, r.layout), measurer || E.fixedMeasurer());
    const add = (level, list) => { for (const p of list || []) { const s1 = said(p.message); problems.push({ level, line: p.line || 0, ...s1, preview: true }); } };
    add('error', s.problems);
    add('warning', s.ok ? s.scene.json().warnings : s.warnings);
    out.scene = s.ok ? s.scene : null;
    out.problems = single(problems, columnsOf(keyboardOf(xml)));
    return out;
  }

  // PackLayouts.convert's why in words; one not known here as it said it
  function refusal(why) {
    const w = why || '';
    let m;
    if (w === 'too big') return '文件太大';
    if (w === 'does not read') return '读不出来';
    if (w === 'not a keyboard listed') return '不是 App 布局列表里的键盘';
    if ((m = /^for a newer app \((.*)\)$/.exec(w))) return '要更新版本的 App（' + m[1] + '）';
    if ((m = /^its fragment (.*) does not read$/.exec(w))) return '它用的片段 ' + m[1] + ' 读不出来';
    if ((m = /^its id is (.*)$/.exec(w))) return '里面写的 id 是 ' + m[1] + '，和文件名不一样';
    if ((m = /^its family is (.*), the app's (.*)$/.exec(w))) return '种类是 ' + m[1] + '，App 的这块是 ' + m[2];
    if ((m = /^the app's (.*) does not read$/.exec(w))) return 'App 自带的 ' + m[1] + ' 读不出来';
    if ((m = /^made one that does not take: (.*)$/.exec(w))) return '转出来的布局检查不过：' + m[1];
    if ((m = /^over (\S+) when= alternatives an include's and its rows' make$/.exec(w))) return '它用的片段和片段里的行，when= 条件合起来超过 ' + m[1] + ' 种';
    if ((m = /^it has no slot \[(.*)\]$/.exec(w))) return '少了 App 这块必有的位置：' + m[1].split(', ').map((k) => SLOT_LABEL[k] || k).join('、');
    if ((m = /^it has no key \[(.*)\]$/.exec(w))) return '少了 App 这块必有的键：' + m[1].split(', ').map((k) => KEY_LABEL[k] || k).join('、');
    return w || '转不出来';
  }

  /**
   * A theme pack's boards a layout can start from (§12.4 打开 .theme): of [d] (the theme maker's document, M.open's), each
   * of [bases] (the app's listed boards, in their order) its `layouts/` has a file of, made one of the user's as the
   * app makes it on import (E.convertPackLayout, PackLayouts.convert, with the pack's fragments): `{board, ok, id, name,
   * text}`, or `{board, ok: false, why}`. [theme] the pack's theme read (its name and `<meta>` the layout's); [version]
   * the app's. The conversion's `renames` (the user's settings of a key renamed carried over) are the app's alone:
   * the page has none to carry.
   */
  function themeBoards(E, d, theme, bases, version) {
    const fragments = {};
    for (const [file, xml] of Object.entries(d.layouts)) if (!bases.includes(file.replace(/\.xml$/, ''))) fragments[file.replace(/\.xml$/, '')] = xml;
    const m = theme.info(false).meta;
    const meta = m ? { author: m.author || null, license: m.license || null } : null;
    return bases.filter((b) => typeof d.layouts[b + '.xml'] === 'string').map((board) => {
      const c = E.convertPackLayout(theme.name, meta, board, d.layouts[board + '.xml'], fragments, version);
      return c.ok ? { board, ok: true, id: c.id, name: c.name, text: c.text } : { board, ok: false, why: refusal(c.why) };
    });
  }

  root.YoumoLayoutMaker = {
    PUNCTUATION: M.ZH_PUNCTUATION,
    BASE_LABEL, FAMILY_LABEL, PAD_LABEL, SLOT_LABEL, SCROLL_LABEL, DIRECTIONS, IMES, SHIFTS, FIELDS, FORMS, AT, ENV, WORDS,
    words, said, whereWords, whenWords, findings, info, setId, withAttr, setKeyboard, setMeta, idProblem, nameProblem, suggested, fromBuiltin, fromExample, openText, withoutGestures, fileName, saveCheck,
    restoreEnv, shape, envJson, check, themeBoards, refusal,
  };
})(typeof window !== 'undefined' ? window : globalThis);
