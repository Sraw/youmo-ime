// 更多 and 保存: the rarer tabs in a list, each with what is on it, and the last step: name, save, onto the phone.
(function (root) {
  'use strict';
  const panels = root.YoumoPanels;
  const F = root.YoumoForm;

  const count = (xml, name) => F.elements(xml, name).length;
  /** The tabs under 更多: `[id, what is on it]`, in words of the document's own where it says something. */
  const MORE = [
    ['text', '角标、字体、换图标'],
    ['bar', '底色、候选字、工具栏'],
    ['popup', '按键气泡、长按弹出、菜单'],
    ['window', '悬浮、单手、剪贴板、表情'],
    ['size', '高度、边距、键缝'],
    ['motion', '按下时怎么动'],
    ['sounds', (xml) => {
      const n = Object.keys(F.sounds(xml)).filter((k) => k !== 'keys').length + F.keySounds(xml).length;
      return n ? '加了 ' + n + ' 个' : '还没加';
    }],
    ['pet', (xml) => (count(xml, 'pet') ? '有一只' : '还没加')],
    ['info', (xml) => F.meta(xml).author || '作者、许可、预览图'],
    ['source', 'theme.xml，给会写的人和 AI 用'],
  ];

  function renderMore(el, api) {
    const { h } = panels.ui;
    const d = api.doc();
    el.append(h('div', { className: 'list' }, ...MORE.map(([id, about]) => {
      const p = panels.find((x) => x.id === id);
      const b = h('button', { type: 'button' }, h('b', { textContent: p ? p.label : '源码' }),
        h('span', { className: 'muted', textContent: typeof about === 'string' ? about : d ? about(d.xml) : '' }));
      b.dataset.tab = id;
      return b;
    })));
  }

  function renderSave(el, api) {
    const { h, row } = panels.ui;
    const errors = api.problems().filter((p) => p.level === 'error').length;
    el.append(
      row('名字', panels.nameField(api)),
      h('p', { className: 'muted', textContent: '手机上有同名的主题时，导入会把它换掉：做第二个时换个名字。' }),
      h('p', { className: 'legible ' + (errors ? 'bad' : 'good'), textContent: errors ? '有 ' + errors + ' 个错误，App 导入不了：先按「问题」里写的改好。' : '没有错误，可以保存。' }),
      h('p', {}, h('button', { type: 'button', className: 'primary', textContent: '保存 .theme', on: { click: () => api.save() } })),
      h('h3', { textContent: '怎么放到手机上' }),
      api.ways(),
    );
  }

  panels.MORE = MORE.map((m) => m[0]);
  panels.push({ id: 'more', label: '更多', render: renderMore });
  panels.push({ id: 'save', label: '保存', render: renderSave });
})(typeof window !== 'undefined' ? window : globalThis);
