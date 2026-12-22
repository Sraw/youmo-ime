// The app's icons in words and in pictures: what a list of them shows beside the name the source has.
(function (root) {
  'use strict';
  const panels = root.YoumoPanels;
  const LABEL = {
    enter: '换行', go: '前往', search: '搜索', send: '发送', next: '下一项', done: '完成', previous: '上一项',
    backspace: '退格', language: '切换输入法', space: '空格', shift: 'Shift', 'shift-once': 'Shift 按过', 'shift-locked': '大写锁定', 'number-pad': '数字键盘',
    lock: '锁', 'lock-open': '锁打开', emoji: '表情', voice: '语音', 'arrow-upward': '向上', 'arrow-downward': '向下', 'short-text': '重输',
    'select-all': '全选', 'content-copy': '复制', 'content-cut': '剪切', 'content-paste': '粘贴', undo: '撤销', redo: '重做', 'delete-sweep': '清空', restore: '恢复删掉的',
    'field-start': '到开头', 'field-end': '到结尾', 'select-to-start': '选到开头', 'select-to-end': '选到结尾', 'cursor-move': '移动光标', clipboard: '剪贴板', 'quick-input': '快捷输入',
    'trad-simp': '繁体', 'trad-simp-off': '简体', 'choose-keyboard': '选键盘', 'choose-input-method': '选输入法', 'hide-keyboard': '收起键盘', 'swipe-select': '滑动选字',
    'stroke-h': '笔画横', 'stroke-s': '笔画竖', 'stroke-p': '笔画撇', 'stroke-n': '笔画捺', 'stroke-z': '笔画折',
    'toolbar-expand': '展开工具栏', 'toolbar-collapse': '收起工具栏', more: '更多', 'full-width': '全角', 'full-width-off': '半角', punctuation: '中文标点', 'punctuation-off': '英文标点',
    floating: '悬浮键盘', 'floating-dock': '放回底部', 'floating-resize': '悬浮改大小', 'one-handed': '单手键盘', 'one-handed-exit': '退出单手', 'habits-off': '暂停学习', 'clear-recent': '忘掉刚打的',
    theme: '主题', 'input-method-settings': '输入法设置', 'keyboard-settings': '键盘设置', 'app-settings': 'App 设置', handwriting: '手写', 'word-hint': '单词提示', 'word-hint-off': '单词提示关',
    'number-row': '数字行', 'cursor-left': '光标左移', 'cursor-right': '光标右移', 'key-sound': '按键音', 'key-sound-off': '按键音关', vibration: '振动', 'vibration-off': '振动关',
    'candidates-expand': '展开候选', 'candidates-collapse': '收起候选', 'candidates-prev': '上一页候选', 'candidates-next': '下一页候选', 'predictions-close': '关掉联想',
    'touch-keyboard': '屏幕键盘', prediction: '联想', 'prediction-off': '联想关', 'clipboard-search': '搜剪贴板',
    symbols: '符号', chaizi: '拆字', 'candidate-reading': '候选词注音', toolbar: '工具栏', 'filter-kind': '笔画/声调筛选', singles: '只列单字', 'tone-1': '一声', 'tone-2': '二声', 'tone-3': '三声', 'tone-4': '四声',
  };
  /** [name] in words, the name itself for one of the theme's own. */
  panels.iconLabel = (name) => LABEL[name] || name;

  /** An icon as the page draws them ([icon]: `{vw, vh, vx?, vy?, paths}` or `{image}`), [size] px, in the words' colour. */
  panels.iconPicture = (icon, size = 24) => {
    if (!icon) return null;
    if (icon.image) {
      const c = Object.assign(document.createElement('canvas'), { width: 2 * size, height: 2 * size });
      const k = Math.min(2 * size / icon.width, 2 * size / icon.height);
      c.getContext('2d').drawImage(icon.image, size - icon.width * k / 2, size - icon.height * k / 2, icon.width * k, icon.height * k);
      // a picture's src is what ui.js's sync can tell apart; a canvas drawn anew it would leave as it was
      return Object.assign(document.createElement('img'), { src: c.toDataURL(), alt: '', width: size, height: size, className: 'icon-thumb' });
    }
    const el = (name, attrs) => { const e = document.createElementNS('http://www.w3.org/2000/svg', name); for (const [k, v] of Object.entries(attrs)) if (v != null) e.setAttribute(k, v); return e; };
    const svg = el('svg', { viewBox: [icon.vx || 0, icon.vy || 0, icon.vw, icon.vh].join(' '), width: size, height: size, class: 'icon-thumb', 'aria-hidden': 'true' });
    for (const p of icon.paths) {
      const own = p.fill == null ? 'currentColor' : '#' + (p.fill & 0xffffff).toString(16).padStart(6, '0');
      svg.append(el('path', p.stroke != null ? { d: p.d, transform: p.transform, opacity: p.alpha, fill: 'none', stroke: 'currentColor', 'stroke-width': p.stroke }
        : { d: p.d, transform: p.transform, opacity: p.alpha, fill: own, 'fill-rule': p.rule }));
    }
    return svg;
  };
})(typeof window !== 'undefined' ? window : globalThis);
