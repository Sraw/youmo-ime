// 栏: the candidate bar, its candidates and their parts, the lines between them, the
// expanded candidates' panel, the code being typed and the toolbar's buttons (T6a, T6b: what BarLook reads). The
// preview shows the bar above the keyboard (换手机看 → 候选栏样例).
(function (root) {
  'use strict';
  const panels = root.YoumoPanels;
  const fill = { prop: 'fill', label: '底色', kind: 'color' };
  const color = { prop: 'color', label: '文字颜色', kind: 'color' };
  const PARTS = [
    { id: 'bar', title: '候选栏', select: 'bar', props: [
      Object.assign({}, fill, { note: '颜色或 picture(…)（透出背景图）；渐变、图片画不出来' }),
      { prop: 'height', label: '高度', kind: 'percent', min: 80, max: 140, note: '按候选字号算出的高度的百分比' },
    ] },
    { id: 'candidate', title: '候选词', select: 'candidate', props: [
      fill, color, { prop: 'radius', label: '圆角', kind: 'radius' },
      { prop: 'inset', label: '底色内缩', kind: 'inset' },
      { prop: 'padding', label: '字两边留白', kind: 'inset', note: '只看左右' },
      { prop: 'gap', label: '间距', kind: 'dp', max: 24, step: 0.5 },
      { prop: 'font', label: '字体', kind: 'font' },
      { prop: 'weight', label: '字重', kind: 'choice', options: [['300', '细'], ['400', '常规'], ['700', '粗']] },
      { prop: 'label-style', label: '序号', kind: 'choice', options: [['none', '没有'], ['number', '数字'], ['dot', '圆点']] },
    ] },
    { id: 'first', title: '第一个候选（空格上屏的）', select: 'candidate:first', props: [
      Object.assign({}, fill, { note: '不设时不垫；App 设置里打开「首选加底色」（默认关）时垫一块主题色调淡的底，预览不画；transparent 连这块也不画。要 0.7.0 以上的输入法，以前的版本不垫' }), color,
    ] },
    { id: 'selected', title: '选中的候选（实体键盘）', select: 'candidate:selected', props: [fill, color] },
    { id: 'pressed', title: '按下的候选', select: 'candidate:pressed', props: [{ prop: 'overlay', label: '盖的颜色', kind: 'color' }] },
    { id: 'label', title: '候选的序号', select: 'candidate label', props: [color] },
    { id: 'comment', title: '候选的注释', select: 'candidate comment', props: [color] },
    { id: 'divider', title: '分隔线', select: 'candidates-divider', props: [Object.assign({}, fill, { label: '颜色' })] },
    { id: 'panel', title: '展开候选的面板', select: 'candidates-panel', props: [fill] },
    { id: 'preedit', title: '预编辑（正在打的字）', select: 'preedit', props: [
      color, { prop: 'underline', label: '下划线', kind: 'border' }, { prop: 'cursor-color', label: '光标颜色', kind: 'color' },
    ] },
    { id: 'toolbar', title: '工具栏按钮', select: 'toolbar', props: [fill, { prop: 'radius', label: '圆角', kind: 'radius', note: '不设是圆' }, { prop: 'icon-color', label: '图标颜色', kind: 'color' }] },
    { id: 'toolbar-pressed', title: '工具栏按钮按下', select: 'toolbar:pressed', props: [{ prop: 'overlay', label: '盖的颜色', kind: 'color' }] },
    { id: 'toolbar-on', title: '工具栏按钮开着', select: 'toolbar:selected', props: [fill, { prop: 'icon-color', label: '图标颜色', kind: 'color' }] },
  ];

  // the bar's buttons by their icons' names, one of the two where a button has two (either is both's: ToolIconSizes)
  const TOOLS = ['toolbar-expand', 'undo', 'redo', 'cursor-move', 'clipboard', 'emoji', 'voice', 'hide-keyboard', 'trad-simp', 'full-width', 'punctuation',
    'floating', 'one-handed', 'habits-off', 'clear-recent', 'theme', 'input-method-settings', 'choose-keyboard', 'quick-input', 'handwriting', 'word-hint',
    'number-row', 'cursor-left', 'cursor-right', 'key-sound', 'vibration', 'language', 'keyboard-settings', 'more', 'candidates-expand', 'predictions-close',
    'app-settings', 'clipboard-search', 'lock'];
  // a button's icon in its other state: the engine's to say (ui.js gives it)
  const twin = (n) => panels.iconTwin(n);
  const ALL = '';
  const SIZE = { min: 80, max: 140 };
  // the buttons whose size the slider changes; ALL: every one with no size of its own
  let tools = [ALL];
  const toolSelect = (name, scene) => (scene ? '@' + scene + ' ' : '') + (name === ALL ? 'toolbar' : 'toolbar/' + name);
  const bothStates = (name, scene) => (name === ALL ? [ALL] : [name, twin(name)]).map((n) => toolSelect(n, scene));
  const sizeOf = (F, xml, name, scene) => F.groupedValue(xml, bothStates(name, scene).slice(0, 1), 'height') ??
    F.groupedValue(xml, bothStates(name, scene), 'height');

  /** [d] with the icons of [names] at [v] % (null: as the app has them), a button's two states alike and the others of a group as they were. */
  function setToolSize(d, F, names, scene, v) {
    let out = d;
    for (const n of names) {
      const select = toolSelect(n, scene);
      // the one written for it alone is changed where it stands
      const alone = v != null && F.valueOf(out.xml, select, 'height') != null;
      const gone = bothStates(n, scene);
      const xml = F.dropGrouped(out.xml, alone ? gone.slice(1) : gone, 'height');
      out = panels.next(out, xml);
      if (v != null) out = panels.setProp(out, F, select, 'height', 'percent', v);
    }
    return out;
  }

  function sizes(el, api, part, scene) {
    if (part.id !== 'toolbar') return;
    const { h, row, slider } = panels.ui;
    const F = root.YoumoForm;
    const label = (n) => (n === ALL ? '全部按钮' : root.YoumoMaker.iconLabel(n));
    const now = tools.map((n) => sizeOf(F, api.doc().xml, n, scene));
    const same = now.every((v) => v === now[0]) ? now[0] : null;
    const base = sizeOf(F, api.doc().xml, ALL, scene) ?? '100%';
    const names = TOOLS.concat(tools.filter((n) => n !== ALL && !TOOLS.includes(n)));
    const list = h('select', { id: 'tool-pick', on: { change: () => { tools = [list.value]; api.rerender(); } } },
      [ALL].concat(names).map((n) => h('option', { value: n, textContent: label(n) })));
    list.value = tools[0];
    const put = (v) => api.apply((d) => setToolSize(d, F, tools, scene, v));
    el.append(h('h3', { textContent: '图标大小' }), row('按钮', list),
      h('p', { className: 'muted', id: 'tools-picked', textContent: tools.length > 1 ? '选中的按钮：' + tools.map(label).join('、')
        : '也可以点预览里的工具栏按钮；按住 Shift 或打开「加选」点几个，一起改' }),
      row('大小', slider(same == null ? null : parseFloat(same), put, Object.assign({ unit: '%', shown: parseFloat(tools[0] === ALL ? '100' : base) }, SIZE)),
        h('button', { type: 'button', id: 'tool-reset', textContent: '恢复默认', disabled: now.every((v) => v == null), on: { click: () => put(null) } })),
      h('p', { className: 'muted', textContent: '只改图标，按钮的位置、点按范围和栏高不变，放不下时自动缩小。0.8.1 起的 App 才有，旧版照常导入，图标是原来的大小' }));
  }

  for (const p of PARTS) p.shows = { bar: p.id.startsWith('toolbar') ? 'idle' : 'typing' };

  // the bar is one over every window form: and every field: only these scenes tell it apart (ThemeReader's unplacedBar)
  panels.widgetTab({ id: 'bar', label: '候选栏', parts: PARTS, scenes: ['compact', 'landscape', 'flat', 'dark'], after: sizes });
  const tab = panels.find((p) => p.id === 'bar');
  const placed = tab.place;
  tab.place = (select, prop) => {
    const m = /^(@\S+\s+)?toolbar(?:\/([\w-]+))?$/.exec(select.trim());
    if (!m || (prop && prop !== 'height') || (!m[2] && !prop)) return placed(select, prop);
    tools = [m[2] || ALL];
    return placed((m[1] || '') + 'toolbar');
  };
  /** The preview's toolbar button [name] tapped: alone, or with [more] added to or dropped from those chosen. */
  tab.takeTool = (name, more) => {
    const was = tools.filter((n) => n !== ALL && n !== name);
    tools = !more ? [name] : tools.includes(name) ? (was.length ? was : [name]) : was.concat(name);
    // in the scene chosen
    placed(toolSelect(ALL, tab.scene()));
  };
  tab.tools = () => tools;
  /** The buttons the preview draws: [sample], the last of them given up for those chosen that are not among them. */
  tab.drawn = (sample) => {
    const out = sample.slice();
    for (const n of tools.filter((x) => x !== ALL && !sample.includes(x))) {
      let at = out.length - 1;
      while (at >= 0 && tools.includes(out[at])) at--;
      if (at >= 0) out[at] = n;
    }
    return out;
  };
  Object.assign(tab.ops, { setToolSize, toolSelect, sizeOf });
})(typeof window !== 'undefined' ? window : globalThis);
