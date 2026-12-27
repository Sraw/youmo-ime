// youmo-form-dom: a tab's form drawn again without breaking what is being typed in it, for both makers' pages.
(function (root) {
  'use strict';
  const CONTROLS = 'input, select, textarea, button';
  const typedIn = (el) => !!el && (el.tagName === 'TEXTAREA' || (el.tagName === 'INPUT' && !/^(checkbox|radio|button|range|color|file)$/.test(el.type)));

  /** What finds a control again in a tab drawn anew: its row and place, not its index, as rows added or removed shift that. */
  function controlKey(c) {
    const row = c.closest('.row, .group, p, li, tr');
    const what = row && row.querySelector('.what');
    const inRow = row ? [...row.querySelectorAll(CONTROLS)].indexOf(c) : -1;
    return c.tagName + '|' + (what ? what.textContent : '') + '|' + (c.getAttribute('aria-label') || '') + '|' + inRow + '|' + (what ? '' : c.textContent || c.type);
  }

  // keeps [to]'s nodes; false where the controls differ (the tab is redrawn); [skip] keeps the field being typed in
  function sync(to, from, skip) {
    if (to.nodeType !== from.nodeType || to.nodeName !== from.nodeName) return false;
    if (to.nodeType === Node.TEXT_NODE) { if (to.data !== from.data) to.data = from.data; return true; }
    if (to.nodeType !== Node.ELEMENT_NODE) return true;
    // a control's handlers hold what it was drawn for: where that differs the part is replaced, never kept with stale handlers
    const what = (e) => (e.matches('.row') ? e.querySelector('.what')?.textContent ?? null : null);
    if (to.dataset.key !== from.dataset.key || what(to) !== what(from)) {
      if (to.contains(skip)) return false;
      to.replaceWith(from);
      return true;
    }
    const kids = to.childNodes.length === from.childNodes.length;
    if (!to.matches(CONTROLS) && !to.querySelector(CONTROLS) && !from.querySelector(CONTROLS)) {
      if (!kids || !to.isEqualNode(from)) to.replaceWith(from);
      return true;
    }
    if (!kids || (to.tagName === 'INPUT' && to.type !== from.type)) return false;
    // read before the children: an <option> synced across is moved out of [from], and its value with it
    const value = 'value' in from ? from.value : undefined;
    const checked = from.checked;
    for (let i = from.childNodes.length - 1; i >= 0; i--) if (!sync(to.childNodes[i], from.childNodes[i], skip)) return false;
    if (to.className !== from.className) to.className = from.className;
    if (to.matches(CONTROLS) && to !== skip) {
      if (value !== undefined && to.value !== value) to.value = value;
      if (to.checked !== checked) to.checked = checked;
      to.disabled = from.disabled;
      to.title = from.title;
      for (const name of ['placeholder', 'list']) {
        if (to.getAttribute(name) === from.getAttribute(name)) continue;
        if (from.hasAttribute(name)) to.setAttribute(name, from.getAttribute(name)); else to.removeAttribute(name);
      }
    }
    return true;
  }

  /** The form in [edit], one tab of it shown: `tab()` its element, `show()` draws it anew. */
  function keeper(edit, { tab, show }) {
    // Ctrl+Z there is the field's own undo, and only its text survives a rebuild
    let dirty = null;
    edit.addEventListener('input', (e) => { if (typedIn(e.target)) dirty = e.target; });
    edit.addEventListener('change', (e) => { if (e.target === dirty) dirty = null; }, true);
    // typed back to what it was: no change event, so the field is let go on leaving it
    let focusValue = null;
    edit.addEventListener('focusin', (e) => { focusValue = e.target.value; });
    edit.addEventListener('focusout', (e) => { if (e.target === dirty && e.target.value === focusValue) dirty = null; });

    const focusedKey = (el) => (el.contains(document.activeElement) && document.activeElement.matches(CONTROLS) ? controlKey(document.activeElement) : null);
    function focusAgain(el, key) {
      const again = key && [...el.querySelectorAll(CONTROLS)].find((c) => controlKey(c) === key);
      if (again) again.focus({ preventScroll: true });
    }

    // an input method's letters not chosen yet are the field's text once it is taken away: the tab waits for the word
    let composed = null;
    let waiting = false;
    edit.addEventListener('compositionstart', (e) => { composed = e.target; });
    const composedOver = () => { composed = null; if (waiting) rebuildSoon(); };
    edit.addEventListener('compositionend', composedOver);
    // a field the page sets in the middle of a word (undo) gets no compositionend in Chromium
    edit.addEventListener('focusout', composedOver);

    // redrawn a task later: on touch the old field's change fires inside the next tap's mousedown, before focus moves
    let rebuilding = null;
    function rebuildSoon() {
      clearTimeout(rebuilding);
      rebuilding = setTimeout(() => {
        const a = document.activeElement;
        waiting = !!composed && composed === a;
        if (waiting) return;
        const typed = typedIn(a) && a === dirty && tab().contains(a) ? { value: a.value, from: a.selectionStart, to: a.selectionEnd, key: controlKey(a) } : null;
        show();
        const b = document.activeElement;
        if (typed && typedIn(b) && controlKey(b) === typed.key && b.value !== typed.value) {
          b.value = typed.value;
          dirty = b;
          try { b.setSelectionRange(typed.from, typed.to); } catch (e) { /* a number field has no caret */ }
        }
      }, 0);
    }

    return {
      rebuildSoon,
      /** [el] is a field typed in and not left yet. */
      typing: (el) => el === dirty,
      /**
       * The tab made as [fresh] (an element with the tab's new nodes), its own nodes kept, so the field typed in, its
       * caret and a touch keyboard over it stay; [external]: not by an edit here (undo), the field typed in included.
       */
      update(fresh, external = false) {
        const el = tab();
        const active = document.activeElement;
        const skip = !external && el.contains(active) && typedIn(active) && active === dirty ? active : null;
        const key = focusedKey(el);
        const same = el.childNodes.length === fresh.childNodes.length && [...fresh.childNodes].every((n, i) => sync(el.childNodes[i], n, skip));
        if (!same) { rebuildSoon(); return; }
        if (key && !el.contains(document.activeElement)) focusAgain(el, key);
      },
      /** [draw] fills the tab anew; the control focused before it is again. */
      redraw(draw) {
        const el = tab();
        const key = focusedKey(el);
        draw(el);
        focusAgain(el, key);
      },
    };
  }

  root.YoumoFormDom = { typedIn, keeper };
})(typeof window !== 'undefined' ? window : globalThis);
