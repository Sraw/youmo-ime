// The problems list in Chinese: the engine says what is wrong in English, by line; here each is said once, in words, with
// the control that puts it right.
(function (root) {
  'use strict';
  const panels = root.YoumoPanels;
  const F = root.YoumoForm;

  const PROP = {
    fill: '底色', color: '字的颜色', 'icon-color': '图标颜色', font: '字体', 'font-han': '汉字的字体', 'font-latin': '字母的字体', size: '大小', weight: '粗细',
    radius: '圆角', border: '描边', shadow: '阴影', 'inner-shadow': '内阴影', depth: '厚度', inset: '键缝', shape: '形状', press: '按下效果', overlay: '按下时盖的颜色',
    sticker: '贴纸', stroke: '字的描边', 'text-shadow': '字的阴影', offset: '位置', rotation: '转的角度', spacing: '字距', opacity: '透明度', padding: '留白', gap: '间距',
    scale: '大小', align: '位置', 'letter-spacing': '字距', content: '键上显示的内容', appear: '出现动画', transition: '状态过渡', 'press-scale': '按下缩放', 'press-sink': '按下下沉', effect: '按键特效', tail: '尾巴',
    height: '高度', width: '宽度', 'side-padding': '两侧边距', 'bottom-padding': '底部边距', blur: '模糊', brightness: '亮度', underline: '下划线', 'cursor-color': '光标颜色',
    'ink-color': '笔迹颜色', 'ink-width': '笔迹粗细', 'label-style': '序号', value: '值', name: '名字', file: '文件', src: '图片', select: '用在哪里（select）', rect: '裁切的位置',
    'min-app': '需要的输入法版本', author: '作者', license: '许可', variants: '有哪几版', version: '格式版本', animated: '动态图', hidden: '藏起来',
  };
  const TAG = { style: '一条样式', color: '颜色', colors: '颜色表', picture: '背景图', cut: '背景图的裁切', font: '字体', icon: '图标', sounds: '按键音', sound: '按键音', key: '单个按键的声音', meta: '信息', theme: '主题', pet: '宠物', path: '图标的线条', svg: '图标', g: '图标' };
  const WIDGET = {
    key: '全部键', keyboard: '键盘', popup: '长按弹出', preview: '按键气泡', menu: '长按菜单', bar: '候选栏', candidate: '候选词', 'candidates-divider': '候选的分隔线', 'candidates-panel': '展开候选的面板',
    preedit: '正在打的字', toolbar: '工具栏按钮', frame: '悬浮外框', handle: '悬浮拖动条', 'side-button': '旁边的按钮', 'split-gap': '分体中间', navbar: '导航栏', clipboard: '剪贴板的条目',
    picker: '符号、表情面板', editing: '编辑面板', voice: '语音面板', panel: '面板', handwriting: '手写',
  };
  const KIND = { letter: '字母键', function: '功能键', space: '空格', enter: '回车' };
  const BOARD = { qwerty: '26 键', nine: '九键', k14: '14 键', k18: '18 键', luan17: '乱序17', zhuyin: '注音', 'zhuyin-nine': '注音九键', stroke: '笔画', number: '数字键盘', symbols: '符号键盘', '*': '所有键盘' };
  const PART = { label: '的字', alt: '的角标', icon: '的图标', comment: '的注释', mic: '的话筒', categories: '的分类栏', swipe: '的滑动标' };
  const word = (list, v) => (list.find(([x]) => x === v) || [, v])[1];
  const prop = (n, tag) => (n === 'src' && /^(sound|key)/.test(tag) ? '文件' : PROP[n] || '「' + n + '」');
  const color = (n) => (!n ? '' : F.COLOR_LABEL[n] ? '「' + F.COLOR_LABEL[n] + '」（' + n + '）' : '「' + n + '」');

  const SELECTOR = new RegExp(String.raw`^(?:([\w*-]+)\/)?(\*|(?:${F.KEY_NAME})?)(?:\.([\w-]+))?(?::([\w-]+))?$`);
  /** Where a style shows, in words: `@landscape qwerty/q:pressed` as 「26 键的 q，横屏时，按下」; a select= not read stays as written. */
  function where(select) {
    if (!select) return '一条样式';
    const list = F.selectors(select);
    const one = list[0] || '';
    const words = one.split(/\s+/);
    const when = [];
    while (words[0] && words[0][0] === '@') {
      const s = words.shift().slice(1);
      when.push(s.startsWith('im=') ? '打' + word(F.IMS, s.slice(3)) + '时' : word(F.SCENES, s));
    }
    const m = SELECTOR.exec(words[0] || '');
    if (!m) return '「' + select + '」';
    const [, board, id, cls, state] = m;
    let what;
    if (board === 'toolbar' && id) what = '工具栏的' + root.YoumoMaker.iconLabel(id) + '按钮';
    else if (board) what = (BOARD[board] || board) + '的' + (id === '*' ? (cls ? '一组键' : '全部键') : ' ' + F.keyOf(id));
    else if (id === 'key' && cls) what = KIND[cls] || '一组键';
    else what = WIDGET[id] || '「' + one + '」';
    if (state) when.push(word(F.STATES, state) === state ? { selected: '选中', first: '第一个', disabled: '不能选' }[state] || state : word(F.STATES, state));
    const part = words[1] && (PART[words[1]] || '的' + words[1]);
    return what + (part || '') + (when.length ? '（' + when.join('、') + '）' : '') + (list.length > 1 ? '等几个键' : '');
  }

  const L = () => F.LIMITS;
  // what a value may be, said after what is wrong with it
  const SHOULD = {
    radius: () => '写 0 到 ' + L().lengthDp + 'dp，比如 8dp', inset: () => '写 0 到 ' + L().lengthDp + 'dp，比如 3dp', border: () => '写「粗细 颜色」，粗细不超过 ' + L().borderDp + 'dp，比如 1dp #cccccc',
    shadow: () => '写「横移 竖移 模糊 颜色」，移动不超过 ' + L().offsetDp + 'dp、模糊也不超过 ' + L().offsetDp + 'dp，比如 0dp 1dp 2dp #33000000', depth: () => '写「厚度 颜色」，厚度不超过 ' + L().depthDp + 'dp，比如 2dp #888888',
    size: () => '写 ' + L().scale[0] + '% 到 ' + L().scale[1] + '%，比如 110%', transition: () => '写时间和快慢，比如 160ms ease-out', weight: () => '写 300、400 或 700',
  };
  SHOULD['inner-shadow'] = SHOULD.shadow;
  const COLOR_HOW = '颜色写成 #rrggbb（比如 #3b6fd8），或者 @ 加别的颜色的名字';
  const KINDS = [
    [/^a colour$/, COLOR_HOW], [/^true or false$/, '只能是 true 或 false'], [/^a positive whole number$/, '要写大于 0 的整数'],
    [/^a number in [[(]([^,]+), ([^)\]]+)[)\]]$/, (a, b) => '要写 ' + a + ' 到 ' + b + ' 的数'], [/^a number 0–1$/, '要写 0 到 1 的数'],
    [/^a version like/, '写成 0.7.3 这样'], [/^a \.png or \.webp file name$/, '要是 .png 或 .webp 文件的名字'], [/^a file name$/, '要是主题里一个文件的名字'], [/^a (colour|icon|font) name$/, '名字只能用字母、数字和 -'],
    [/^light dark$/, '写 light、dark 或 light dark'], [/^1–(\d+) characters$/, (n) => '最多 ' + n + ' 个字'], [/^(20%–90%|0–300dp|0–100dp), portrait then landscape$/, (r) => '先写竖屏、再写横屏的值，各在 ' + r + ' 里'],
    [/^one of (.+)$/, (s) => '只能是 ' + s],
  ];
  const should = (what) => { for (const [re, t] of KINDS) { const m = re.exec(what); if (m) return typeof t === 'string' ? t : t(...m.slice(1)); } return '这里不能这样写'; };
  const quoted = (v) => '「' + (v.length > 40 ? v.slice(0, 40) + '…' : v) + '」';

  const names = (list) => list.split(/[ ,]+/);
  // what is wrong with a sound's file, by what the engine says of it
  const SOUND = [
    [/^over (\d+) KB$/, (n) => '超过 ' + n + ' KB'], [/^over (\d+) ms long/, (n) => '太长，最多 ' + n / 1000 + ' 秒'], [/^not \.ogg, /, () => '不是声音文件：只认 .ogg、.wav、.mp3'], [/^not an Ogg, /, () => '不是 Ogg、WAV 或 MP3 声音'],
    [/^its extension and its content differ \(it is (.+)\)$/, (t) => '名字的后缀不对：里面其实是 ' + t.toUpperCase()], [/^no audio|no data chunk/, () => '里面没有声音'], [/^\d+ channels/, () => '声道太多，只认单声道和双声道'],
    [/ Hz: (\d+)–(\d+) Hz taken$/, (a, b) => '采样率要在 ' + a + ' 到 ' + b + ' Hz 之间'], [/Opus/, () => '是 Ogg Opus，App 不认，换成 Ogg Vorbis、WAV 或 MP3'], [/PCM/, () => '的 WAV 要是 8 位或 16 位 PCM'], [/^truncated/, () => '不完整，像是没下载完'],
    [/./, () => '用不了：文件坏了或格式不常见，重新导出成 WAV 或 MP3 再试'],
  ];
  const ofSound = (what) => { for (const [re, t] of SOUND) { const m = re.exec(what); if (m) return t(...m.slice(1)); } };

  // what is wrong with an SVG, by what the engine says of it (svg_subset.rs)
  const ICON = [
    [/^<([^>]+)> is not allowed in an icon/, (t) => '里面有 <' + t + '>，图标只能用 <svg>、<g>、<path>'], [/^<svg> is not allowed in/, () => '<svg> 里又套了一个 <svg>'], [/^text is not allowed/, () => '里面有文字，要先转成路径'],
    [/^([\w:-]+)= is not allowed on <([^>]+)>$/, (a, t) => '<' + t + '> 上不能写 ' + a + '='], [/^over (\d+) paths$/, (n) => '路径超过 ' + n + ' 条'], [/^over (\d+) numbers/, (n) => '路径太复杂，超过 ' + n + ' 个数'],
    [/^the root is/, () => '不是 SVG'], [/./, () => '里面有 App 不认的写法，用画图软件转成纯路径的 SVG 再试'],
  ];
  const ofIcon = (what) => { for (const [re, t] of ICON) { const m = re.exec(what); if (m) return t(...m.slice(1)); } };

  /** The engine's words for a sound file it refuses (`a.wav: over 1000 ms long`), ours. */
  const sound = (message) => { const m = /^(.+\.\w+): ([\x20-\x7e–×]+)$/.exec(message); return m ? '「' + m[1] + '」' + ofSound(m[2]) : message; };

  // the engine's own words -> ours; [at] `{tag, select, name}`: the element on that line. The first that matches says it
  const RULES = [
    [/^(\S+\.\w+): ([\x20-\x7e–×]+)$/, (m) => '按键音' + sound(m[0])],
    // the page's own of an icon's file (saveProblems), the reason the engine's
    [/^(.+\.\w+)：([\x20-\x7e–×]+)$/, (m) => ({ tab: 'text', text: '图标「' + m[1] + '」用不了：' + ofIcon(m[2]) })],
    [/^<pet> left out: (.+)$/, (m, at) => ({ tab: 'pet', text: '宠物不会画出来：' + chinese({ message: m[1] }, at).message })],
    [/^the (state|sound|font|icon) (\S+) is given twice$/, (m) => ({ state: '宠物的动作', sound: '按键音', font: '字体', icon: '图标' }[m[1]] + '「' + (m[1] === 'state' ? word(panels.find((p) => p.id === 'pet').ops.STATES, m[2]) : m[2]) + '」写了两遍，删掉一个')],
    [/^over (\d+) frames in all$/, (m) => '所有动作的帧加起来超过 ' + m[1] + ' 帧'],
    [/^<pet> needs a <state name="idle">$/, () => ({ tab: 'pet', text: '宠物少了「平时」的图' })],
    [/^the state (drag) plays only/, () => '宠物「拖动」的图只在它站在键盘上面时用得上'],
    [/^the state (\S+) is not one this version knows/, (m) => '宠物没有「' + m[1] + '」这个动作，不起作用'],
    [/^(\S+)= does nothing at the bar's end$/, (m) => '宠物待在候选栏右边时，' + prop(m[1]) + '用不上'],
    [/^(\S+)="([^"]*)" is taken as (\S+?)(?::.*)?$/, (m) => ({ tab: 'pet', text: '宠物的' + ({ align: '位置', 'offset-x': '往里挪', 'offset-y': '往下沉', size: '大小' }[m[1]] || prop(m[1])) + '写的是' + quoted(m[2]) + '，会当成 ' + m[3] })],
    [/^fps=(\S+) is taken as (\S+)$/, (m) => '宠物的快慢（fps）写的是 ' + m[1] + '，会当成 ' + m[2]],
    [/^loop="false" on idle/, () => '宠物「平时」的动作总是循环的'],
    [/^tint= is a PNG's/, () => ({ tab: 'text', text: 'tint 只给 PNG、WebP 图标用；SVG 图标本来就跟着图标颜色走' })],
    [/^radius= of the frame is one radius/, (m, at) => ({ prop: 'radius', text: where(at.select) + '的圆角只有一个值，四个角一样：用写的第一个' })],
    [/^shadow= of the frame has no offset/, (m, at) => ({ prop: 'shadow', text: where(at.select) + '的阴影不能挪位置，只有模糊起作用' })],
    [/over an animated <picture> is not drawn|^blur= on an animated/, () => ({ tab: 'background', text: '动态背景图不能模糊，照原样画' })],
    [/over an animated <picture> is no lighter/, () => ({ tab: 'background', text: '动态背景图上不能再调亮：看一下字清不清楚' })],
    [/^color="follow" is the navigation bar's alone/, () => '「follow」只给导航栏用，这里不起作用'],
    [/ is not supported by this version, ignored$/, (m, at) => (at.tag === 'style' ? where(at.select) : TAG[at.tag] || '这里') + '有一项这个版本不认识，不起作用'],
    [/^(\S+)="([^"]*)" is not a value of (\S+)$/, (m, at) => ({ prop: m[1], text: where(at.select) + '的' + prop(m[1]) + '写的是' + quoted(m[2]) + '，用不了：' + (SHOULD[m[1]] ? SHOULD[m[1]]() : /color$|^fill$|^overlay$/.test(m[1]) ? COLOR_HOW : '换一个值') })],
    [/^value="([^"]*)" is not a colour$/, (m, at) => ({ color: at.name, text: '颜色' + color(at.name) + '写的是' + quoted(m[1]) + '，不是颜色：' + COLOR_HOW })],
    [/^(\S+)="([^"]*)" is not (.+)$/, (m, at) => ({ prop: m[1], text: (TAG[at.tag] || at.tag || '这里') + '的' + prop(m[1], at.tag) + '写的是' + quoted(m[2]) + '，用不了：' + should(m[3]) })],
    [/^@(\S+) is no colour( in the dark colours)?$/, (m, at) => ({ color: at.name, text: '用到了颜色「' + m[1] + '」，可是主题' + (m[2] ? '的深色版' : '') + '没有这个颜色（检查名字，或在「颜色」里加上）' })],
    [/^colours missing: (.+)$/, (m) => { const all = names(m[1]); return { color: all[0], missing: all, text: all.length > 2 ? '缺 ' + all.length + ' 个颜色（' + all.slice(0, 2).map((n) => '「' + (F.COLOR_LABEL[n] || n) + '」').join('、') + '等）' : '缺颜色' + all.map(color).join('、') }; }],
    [/^xmlns= must be /, () => '开头那一行不是 4.0 主题的写法：照「新建」做出来的主题的开头改'],
    [/^variants= is required$/, () => '开头那一行没写有哪几版：浅色、深色，还是两版都有'],
    [/^dark= and variants= both given$/, () => '开头那一行写了两遍有哪几版，删掉一个'],
    [/^the colour (\S+) is not in the light <colors>$/, (m) => ({ color: m[1], text: '颜色' + color(m[1]) + '只有深色版有，浅色版也要有' })],
    [/^the colour (\S+) is given twice$/, (m) => ({ color: m[1], text: '颜色' + color(m[1]) + '写了两遍，删掉一个' })],
    [/^the colour (\S+) is defined by itself$/, (m) => ({ color: m[1], text: '颜色' + color(m[1]) + '绕了一圈又用到它自己，给它一个真正的颜色' })],
    [/^over (\d+) colours$/, (m) => '颜色超过 ' + m[1] + ' 个'],
    [/^over (\d+) styles$/, (m) => '样式超过 ' + m[1] + ' 条'],
    [/^over (\d+) sticker files$/, (m) => '贴纸图片超过 ' + m[1] + ' 张'],
    [/^over (\d+) (\S+)$/, (m) => ({ fonts: '字体', icons: '图标' }[m[2]] || m[2]) + '超过 ' + m[1] + ' 个'],
    [/^a style that sets nothing$/, (m, at) => ({ nothing: true, text: where(at.select) + '有一条空的样式：什么也没设，删掉它就行' })],
    [/^unknown attribute (\S+)=$/, (m, at) => (at.tag === 'style' ? where(at.select) + '写了' : (TAG[at.tag] || '这里') + '写了') + '「' + m[1] + '」，没有这一项：是不是拼错了'],
    [/^select="(.*)" is no selector$/, (m) => '「' + m[1] + '」不知道是指哪些键：检查有没有拼错'],
    [/^select="(.*)": a key's sound is chosen by the key alone/, (m) => ({ tab: 'sounds', text: '单个按键的声音里「' + m[1] + '」只能写是哪个键，不能带深浅色、按下这些' })],
    [/^over (\d+) single keys' sounds$/, (m) => ({ tab: 'sounds', text: '单个按键的声音超过 ' + m[1] + ' 条' })],
    [/^over (\d+) selectors in <sounds>$/, (m) => ({ tab: 'sounds', text: '单个按键的声音一共选了超过 ' + m[1] + ' 个键' })],
    [/^(\S+)="([^"]*)" is no <font>$/, (m) => '用到了字体「' + m[2] + '」，主题里没有：在「字和图标」里传这个字体，或换一个'],
    [/^(\S+)="icon\((.*)\)" is no icon/, (m) => '用到了图标「' + m[2] + '」，App 和主题里都没有'],
    [/^<icon name="(.*)"> is no icon/, (m) => '图标「' + m[1] + '」没有地方用到，不会画出来'],
    [/^(\S+)= is required$/, (m, at) => (TAG[at.tag] || '这里') + '少了' + prop(m[1], at.tag)],
    [/^name= must be 1–(\d+) characters$/, (m) => ({ tab: 'info', text: '主题名要有 1 到 ' + m[1] + ' 个字' })],
    [/^the theme needs the app (\S+) or newer/, (m) => ({ tab: 'info', text: '这个主题要 ' + m[1] + ' 以上的输入法' })],
    [/^size= in % is ignored/, () => '大小写成百分比只对按键气泡有用，别处写 sp'],
    [/^sticker="(.*)" is no PNG or WebP/, (m) => '贴纸「' + m[1] + '」不是 PNG 或 WebP，不会画'],
    [/^fill= on (.+?) is /, (m) => ({ prop: 'fill', text: (WIDGET[m[1]] || m[1]) + '的底色只能是' + (m[1] === 'bar' ? '颜色或透出背景图' : '颜色') + '，渐变和图片画不出来' })],
    [/^toolbar\/(\S+) is no button of the toolbar/, (m) => ({ text: '工具栏没有叫「' + m[1] + '」的按钮，这条样式不起作用：名字是图标的名字，如 emoji、clipboard' })],
    [/^(?:(\S+?)= )?(?:beside|on) .* does nothing/, (m, at) => ({ prop: m[1], text: where(at.select) + (m[1] ? '设了' + prop(m[1]) : '的这条样式') + '，但这里用不上，不起作用' })],
    [/^(\S+?)= (?:on .+ |does nothing beside .+ |on a .+ )?(?:does nothing|is drawn|is ignored)?.*(?:does nothing|ignored|not drawn)/, (m, at) => ({ prop: m[1], text: (at.tag === 'style' ? where(at.select) : TAG[at.tag] || '') + '的' + prop(m[1]) + '在这里用不上，不起作用' })],
    [/^(.*) never matches/, (m) => '「' + m[1] + '」这个场合不会出现，这条样式不起作用'],
    [/^@(\S+) (?:selects nothing|is no input method)/, (m) => '「' + m[1] + '」不是能单独设样子的输入法，这条样式不起作用'],
    [/^label (.*) not within its room/, (m) => '「' + m[1] + '」太长，缩到最小也放不下'],
    [/^the theme could not be read$/, () => '主题读不了'],
    [/^<(\S+?)> is out of order/, (m) => (TAG[m[1]] || '<' + m[1] + '>') + '放的位置不对：依次是信息、颜色、背景图、字体、样式、图标、按键音、宠物'],
    [/^<(\S+?)> is not allowed in <(\S+?)>/, (m) => '<' + m[2] + '> 里不能有 <' + m[1] + '>：是不是拼错了'],
    [/^<(\S+?)(?: .*)?> given twice$/, (m) => (TAG[m[1]] || '<' + m[1] + '>') + '写了两遍，只留一个'],
    [/^<picture> needs a <cut>$/, () => ({ tab: 'background', text: '背景图没有裁切：在「背景」里拖一下裁切框' })],
    [/^<picture variant="dark">/, () => ({ tab: 'background', text: '深色版的背景图用不上：主题要有深色版，也要先有一张平时的背景图' })],
    [/^<colors variant="dark"> in a theme/, () => '有深色版的颜色，可是主题没写有深色版'],
    [/^<theme> needs one <colors>$/, () => '主题里没有颜色表（<colors>）'],
    [/^(\S+) given twice$/, (m, at) => ({ prop: m[1], text: prop(m[1]) + '写了两遍，只留一个' })],
    [/^a quoted value expected for (\S+)$/, (m) => m[1] + '= 后面的值要用引号括起来'],
    [/^the value of (\S+) not closed$/, (m) => m[1] + '= 的值少了后面的引号'],
    [/^'=' expected after (\S+)$/, (m) => '「' + m[1] + '」后面少了等号'],
    [/^<\/(\S+?)> closes <(\S+?)>$/, (m) => '开头是 <' + m[2] + '>，结尾却写成了 </' + m[1] + '>'],
    [/^<(\S+?)>? ?not closed$/, (m) => '<' + m[1].replace(/>$/, '') + '> 没有结尾'],
    [/^the entity |^'&' not/, () => '「&」要写成 &amp;'],
    [/^text in <(\S+?)>: "(.*)"$/, (m) => '<' + m[1] + '> 里多了文字「' + m[2] + '」'],
    [/expected|not closed|no root element|text after the root|DOCTYPE|CDATA|comment|declaration|processing|'<' in/, () => '这一行的写法不对（少了括号、引号，或多了字）'],
    [/^the file is over (\d+) characters$/, (m) => '主题文字超过 ' + m[1] + ' 个字符'],
  ];

  /** [p] `{level, line, message}` in Chinese, with what a click goes to: `{…, message, raw, tab?, prop?, select?, color?}`. */
  function chinese(p, at) {
    const bare = p.message.replace(/^(?!<pet> left out)<[\w-]+>: /, '');
    const given = Object.assign({}, p, { raw: p.message, select: at.tag === 'style' ? at.select : undefined });
    for (const [re, say] of RULES) {
      const m = re.exec(bare);
      if (!m) continue;
      const said = say(m, at);
      return Object.assign(given, typeof said === 'string' ? { message: said } : Object.assign({}, said, { message: said.text }));
    }
    // the page's own, in Chinese as they are
    if (/[\u4e00-\u9fff]/.test(p.message)) return Object.assign({}, p, /看清|看不清/.test(p.message) ? { color: 'keyText' } : {});
    // the engine's words stay on the line's title, for whoever reads the source
    return Object.assign(given, { message: (at.tag === 'style' ? where(at.select) + '：' : '') + (p.line ? '这一行' : '主题里') + '有一处写得不对，到源码里看' });
  }

  /**
   * What a problem on a line of [xml] is about: `{tag, name, select}` of the element that starts there (an attribute's
   * line may be a later one's), of several the one with what [message] quotes; only what they agree on where that tells none.
   */
  function lines(xml) {
    const starts = [0];
    for (let i = xml.indexOf('\n'); i >= 0; i = xml.indexOf('\n', i + 1)) starts.push(i + 1);
    const all = [...F.uncommented(xml).matchAll(/<([\w-]+)([^<]*)/g)].map((m) => ({ at: m.index, end: m.index + m[0].trimEnd().length, tag: m[1], attrs: F.attrsOf(m[0]).map(([k, v]) => [k, v]) }));
    return (line, message) => {
      if (!line || !starts[line - 1] && line !== 1) return {};
      const [from, to] = [starts[line - 1], starts[line] ?? xml.length];
      let here = all.filter((e) => e.at >= from && e.at < to);
      if (!here.length) here = all.filter((e) => e.at < from && e.end > from).slice(-1);
      const [, tag] = /^<([\w-]+)>: /.exec(message) || [];
      if (here.some((e) => e.tag === tag)) here = here.filter((e) => e.tag === tag);
      if (here.length > 1) {
        const [, n, v] = /(?:^|: )([\w-]+)="([^"]*)" is /.exec(message) || [];
        const color = /^@(\S+) is no colour/.exec(message);
        const has = (e) => (n ? e.attrs.some(([k, x]) => k === n && x === v) : color ? e.attrs.some(([, x]) => new RegExp('@' + color[1] + '(?![\\w-])').test(x)) : false);
        if (here.some(has)) here = here.filter(has);
      }
      const same = (of) => (here.length && here.every((e) => of(e) === of(here[0])) ? of(here[0]) : undefined);
      const attr = (k) => (e) => (e.attrs.find((a) => a[0] === k) || [])[1];
      return { tag: same((e) => e.tag), name: same(attr('name')), select: same(attr('select')) };
    };
  }

  /**
   * [list] of the engine's problems with [xml] as the page lists them: in Chinese, each mistake once. A colour written
   * wrong makes it missing, and every style that uses it wrong too; a style whose one property is wrong sets nothing:
   * only the first of each is the user's to put right.
   */
  function tidy(list, xml) {
    const at = lines(xml);
    const on = list.map((p) => at(p.line, p.message));
    const gone = new Set(); // colours a problem already told of leaves without a value
    const first = (i) => on[i].tag === 'color' && on[i].name;
    list.forEach((p, i) => { if (first(i) && /is not a colour$|is not a value|is required|defined by itself/.test(p.message)) gone.add(on[i].name); });
    for (let more = true; more;) {
      more = false;
      list.forEach((p, i) => {
        const m = /@(\S+) is no colour/.exec(p.message);
        if (m && first(i) && !gone.has(on[i].name)) { gone.add(on[i].name); more = true; }
      });
    }
    const seen = new Set();
    const told = new Set(); // colours said to be missing
    const wrong = new Set(list.filter((p) => p.line && !/sets nothing$/.test(p.message)).map((p) => p.line));
    const out = [];
    list.forEach((p, i) => {
      let q = p;
      // the page writes min-app= itself as it saves
      if (/^the theme uses what \S+ added/.test(p.message)) return;
      if (/a style that sets nothing$/.test(p.message) && wrong.has(p.line)) return;
      const lacks = /^colours missing: (.+)$/.exec(p.message);
      if (lacks) {
        const left = names(lacks[1]).filter((n) => !gone.has(n));
        for (const n of left) told.add(n);
        if (!left.length) return;
        q = Object.assign({}, p, { message: 'colours missing: ' + left.join(' ') });
      }
      const dark = /^the colour (\S+) is not in the light/.exec(p.message);
      if (dark && (told.has(dark[1]) || gone.has(dark[1]))) return;
      const uses = /@(\S+) is no colour/.exec(p.message);
      if (uses) {
        const n = uses[1];
        // a colour of its own that a wrong one leaves without a value is not a second mistake
        if (told.has(n) || (gone.has(n) && !first(i)) || (gone.has(n) && n !== on[i].name)) return;
        told.add(n);
      }
      const c = chinese(q, on[i]);
      const key = [c.level, c.message, uses ? '' : c.line].join('|');
      if (seen.has(key)) return;
      seen.add(key);
      out.push(c);
    });
    return out;
  }

  panels.said = { tidy, where, PROP, BOARD, sound };
})(typeof window !== 'undefined' ? window : globalThis);
