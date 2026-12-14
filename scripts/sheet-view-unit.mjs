#!/usr/bin/env node
//  sheet-view-unit.mjs: fast pure-Node DOM unit tests for ui-src/sheet/view.js
//  covering click-to-reference formula entry and Ctrl+Z / Ctrl+Y undo/redo.
//
//  Usage: node scripts/sheet-view-unit.mjs
import { readFileSync } from 'fs';
import { dirname, join } from 'path';
import { fileURLToPath } from 'url';
import vm from 'vm';
import { makeCheck } from './lib/harness.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');
const blank = readFileSync(join(root, 'ui-src', 'sheet', 'blank.fods'), 'utf8');
const sheetJs = readFileSync(join(root, 'code', 'nex', 'lattice', 'ui-app', 'sheet.js'), 'utf8');
const check = makeCheck();

// ── minimal DOM shim for mounting view.js without a browser ──────────────
class ClassList {
  constructor(el) { this.el = el; this.set = new Set(); }
  _sync() { this.el._className = [...this.set].join(' '); }
  _from(s) { this.set = new Set(String(s || '').trim().split(/\s+/).filter(Boolean)); }
  add(...cs) { cs.forEach((c) => this.set.add(c)); this._sync(); }
  remove(...cs) { cs.forEach((c) => this.set.delete(c)); this._sync(); }
  toggle(c, on) { if (on === undefined) on = !this.set.has(c); if (on) this.set.add(c); else this.set.delete(c); this._sync(); return on; }
  contains(c) { return this.set.has(c); }
}

class FakeEvent {
  constructor(type, init = {}) {
    this.type = type;
    this.bubbles = init.bubbles ?? true;
    this.cancelable = init.cancelable ?? true;
    this.defaultPrevented = false;
    this.target = null;
    this.currentTarget = null;
    Object.assign(this, init);
  }
  preventDefault() { this.defaultPrevented = true; }
}

class FakeElement {
  constructor(tag) {
    this.tagName = tag.toUpperCase();
    this.children = [];
    this.parentNode = null;
    this.style = {};
    this.dataset = {};
    this.attrs = {};
    this.listeners = new Map();
    this.classList = new ClassList(this);
    this._className = '';
    this._value = '';
    this._undo = [];
    this._redo = [];
    this.selectionStart = 0;
    this.selectionEnd = 0;
    this.textContent = '';
    this.scrollTop = 0;
    this.scrollLeft = 0;
    this.clientWidth = 900;
    this.clientHeight = 500;
    this.disabled = false;
    this.readOnly = false;
    this.tabIndex = -1;
  }
  get className() { return this._className; }
  set className(v) { this._className = String(v || ''); this.classList._from(this._className); }
  get value() { return this._value; }
  set value(v) {
    //  programmatic .value assignment resets browser native undo stack
    this._value = String(v ?? '');
    this._undo = [];
    this._redo = [];
    this.selectionStart = this.selectionEnd = this._value.length;
  }
  setSelectionRange(a, b) {
    this.selectionStart = Math.max(0, Math.min(a, this._value.length));
    this.selectionEnd = Math.max(this.selectionStart, Math.min(b, this._value.length));
  }
  setRangeText(text, a = this.selectionStart, b = this.selectionEnd, mode = 'preserve') {
    this._value = this._value.slice(0, a) + text + this._value.slice(b);
    this._undo = [];
    this._redo = [];
    if (mode === 'end') this.selectionStart = this.selectionEnd = a + text.length;
  }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  getAttribute(k) { return this.attrs[k] ?? null; }
  append(...nodes) {
    for (const n of nodes) {
      if (!n) continue;
      if (n._frag) {
        for (const c of n.children) { c.parentNode = this; this.children.push(c); }
        n.children = [];
      } else {
        n.parentNode = this;
        this.children.push(n);
      }
    }
  }
  replaceChildren(...nodes) {
    for (const c of this.children) c.parentNode = null;
    this.children = [];
    this.append(...nodes);
  }
  remove() {
    if (!this.parentNode) return;
    const i = this.parentNode.children.indexOf(this);
    if (i >= 0) this.parentNode.children.splice(i, 1);
    this.parentNode = null;
  }
  contains(node) {
    for (let cur = node; cur; cur = cur.parentNode) if (cur === this) return true;
    return false;
  }
  addEventListener(type, fn) {
    if (!this.listeners.has(type)) this.listeners.set(type, []);
    this.listeners.get(type).push(fn);
  }
  removeEventListener(type, fn) {
    const arr = this.listeners.get(type);
    if (arr) { const i = arr.indexOf(fn); if (i >= 0) arr.splice(i, 1); }
  }
  dispatchEvent(ev) {
    ev.target = ev.target || this;
    for (let cur = this; cur; cur = ev.bubbles ? cur.parentNode : null) {
      ev.currentTarget = cur;
      const arr = cur.listeners.get(ev.type);
      if (arr) for (const fn of [...arr]) fn.call(cur, ev);
    }
    return !ev.defaultPrevented;
  }
  focus() {
    const prev = globalThis.document.activeElement;
    if (prev === this) return;
    globalThis.document.activeElement = this;
    if (prev) prev.dispatchEvent(new FakeEvent('blur', { bubbles: false, relatedTarget: this }));
    this.dispatchEvent(new FakeEvent('focus', { bubbles: false, relatedTarget: prev }));
  }
  blur() {
    if (globalThis.document.activeElement !== this) return;
    globalThis.document.activeElement = globalThis.document.body;
    this.dispatchEvent(new FakeEvent('blur', { bubbles: false, relatedTarget: null }));
  }
  getBoundingClientRect() { return { left: 0, top: 0, width: this.clientWidth, height: this.clientHeight }; }
  querySelectorAll(sel) {
    const out = [];
    const match = (e) => sel.split(',').some((s) => {
      s = s.trim();
      if (s === '[data-look]') return e.dataset.look !== undefined;
      if (s === 'button') return e.tagName === 'BUTTON';
      if (s === 'select') return e.tagName === 'SELECT';
      if (s.startsWith('.')) return e.classList.contains(s.slice(1));
      return e.tagName === s.toUpperCase();
    });
    const walk = (n) => {
      for (const c of n.children) {
        if (match(c)) out.push(c);
        walk(c);
      }
    };
    walk(this);
    return out;
  }
  querySelector(sel) { return this.querySelectorAll(sel)[0] || null; }
}

const winListeners = new Map();
globalThis.addEventListener = (t, fn) => {
  if (!winListeners.has(t)) winListeners.set(t, []);
  winListeners.get(t).push(fn);
};
globalThis.removeEventListener = (t, fn) => {
  const arr = winListeners.get(t);
  if (arr) { const i = arr.indexOf(fn); if (i >= 0) arr.splice(i, 1); }
};
const emitWin = (t, ev) => { for (const fn of [...(winListeners.get(t) || [])]) fn(ev); };
globalThis.matchMedia = () => ({ matches: false });
globalThis.Event = FakeEvent;
globalThis.document = {
  head: new FakeElement('head'),
  body: new FakeElement('body'),
  activeElement: null,
  createElement: (tag) => new FakeElement(tag),
  createDocumentFragment: () => ({ _frag: true, children: [], append(...xs) { this.children.push(...xs); } }),
  execCommand(cmd, _ui, val) {
    const el = globalThis.document.activeElement;
    if (!el || (el.tagName !== 'INPUT' && el.tagName !== 'TEXTAREA')) return false;
    if (cmd === 'insertText') {
      el._undo.push({ v: el._value, s: el.selectionStart, e: el.selectionEnd });
      el._redo = [];
      const a = el.selectionStart, b = el.selectionEnd;
      const t = String(val ?? '');
      el._value = el._value.slice(0, a) + t + el._value.slice(b);
      el.selectionStart = el.selectionEnd = a + t.length;
      el.dispatchEvent(new FakeEvent('input', { bubbles: true }));
      return true;
    }
    if (cmd === 'undo') {
      if (!el._undo.length) return false;
      el._redo.push({ v: el._value, s: el.selectionStart, e: el.selectionEnd });
      const prev = el._undo.pop();
      el._value = prev.v;
      el.selectionStart = prev.s;
      el.selectionEnd = prev.e;
      el.dispatchEvent(new FakeEvent('input', { bubbles: true }));
      return true;
    }
    if (cmd === 'redo') {
      if (!el._redo.length) return false;
      el._undo.push({ v: el._value, s: el.selectionStart, e: el.selectionEnd });
      const next = el._redo.pop();
      el._value = next.v;
      el.selectionStart = next.s;
      el.selectionEnd = next.e;
      el.dispatchEvent(new FakeEvent('input', { bubbles: true }));
      return true;
    }
    return false;
  },
};
globalThis.document.activeElement = globalThis.document.body;
globalThis.window = globalThis;
vm.runInThisContext(sheetJs, { filename: 'sheet.js' });
const { mount } = globalThis.window.LatSheet;

//  pixel centre of cell (r, c) given default HDR_W=46, HDR_H=24, COL_W=85, ROW_H=22
const cellXY = (r, c) => ({ clientX: 46 + c * 85 + 42, clientY: 24 + r * 22 + 11 });

function setup() {
  const host = new FakeElement('lat-sheet');
  document.body.replaceChildren(host);
  let buf = blank;
  const ctl = mount(host, {
    text: blank,
    editable: true,
    name: 'test',
    cur: () => buf,
    onText: (t) => { buf = t; },
    onChange: () => {},
  });
  const scroll = host.querySelector('.ls-scroll');
  const ed = host.querySelector('.ls-ed');
  const fxIn = host.querySelector('input');
  const at = host.querySelector('.ls-at');
  const bar = host.querySelector('.ls-bar');

  const pointerDown = (r, c, opts = {}) => {
    const { clientX, clientY } = cellXY(r, c);
    const md = new FakeEvent('mousedown', { button: 0, buttons: 1, clientX, clientY, ...opts });
    scroll.dispatchEvent(md);
    const pd = new FakeEvent('pointerdown', { button: 0, buttons: 1, pointerType: 'mouse', clientX, clientY, ...opts });
    scroll.dispatchEvent(pd);
    if (!md.defaultPrevented && !pd.defaultPrevented && document.activeElement === fxIn) fxIn.blur();
  };
  const pointerMove = (r, c, opts = {}) => {
    const { clientX, clientY } = cellXY(r, c);
    scroll.dispatchEvent(new FakeEvent('pointermove', { buttons: 1, pointerType: 'mouse', clientX, clientY, ...opts }));
  };
  const pointerUp = () => emitWin('pointerup', new FakeEvent('pointerup', { buttons: 0 }));
  const clickCell = (r, c, opts = {}) => { pointerDown(r, c, opts); pointerUp(); };

  const typeIn = (text) => {
    const target = document.activeElement;
    if (target === ed || target === fxIn) {
      document.execCommand('insertText', false, text);
    }
  };
  const pressKey = (key, opts = {}) => {
    const target = document.activeElement || scroll;
    const ev = new FakeEvent('keydown', { key, ...opts });
    target.dispatchEvent(ev);
    //  simulate browser native undo/redo on focused input/textarea when keydown was not prevented
    if (!ev.defaultPrevented && (opts.ctrlKey || opts.metaKey) && !opts.altKey) {
      const k = key.toLowerCase();
      if (k === 'z' && !opts.shiftKey) document.execCommand('undo');
      else if (k === 'y' || (k === 'z' && opts.shiftKey)) document.execCommand('redo');
    }
    return ev;
  };

  return { host, ctl, scroll, ed, fxIn, at, bar, clickCell, pointerDown, pointerMove, pointerUp, typeIn, pressKey };
}

console.log('==> click-to-reference in view.js');
{
  const g = setup();
  //  seed B2=10, B3=20, B4=30, B7=5
  g.ctl.book.enter(0, 1, 1, '10');
  g.ctl.book.enter(0, 2, 1, '20');
  g.ctl.book.enter(0, 3, 1, '30');
  g.ctl.book.enter(0, 6, 1, '5');

  //  select A1, type '=', click B7 -> inserts B7 rather than aborting entry
  g.clickCell(0, 0);
  check.eq('A1 selected', g.at.textContent, 'A1');
  g.typeIn('=');
  check('typing = opens editor', g.ctl.editing() && g.ed.value === '=');
  g.clickCell(6, 1);
  check('clicking B7 stays in edit mode on A1', g.ctl.editing() && g.at.textContent === 'A1');
  check.eq('clicking B7 inserts B7 into formula', g.ed.value, '=B7');
  check.eq('formula bar mirrors =B7', g.fxIn.value, '=B7');

  //  immediately clicking B2 replaces B7 with B2 (not =B7B2)
  g.clickCell(1, 1);
  check.eq('re-clicking replaces last ref', g.ed.value, '=B2');

  //  typing + then clicking B7 appends B7; Enter commits and computes 10+5=15
  g.typeIn('+');
  g.clickCell(6, 1);
  check.eq('after operator, clicking appends ref', g.ed.value, '=B2+B7');
  g.pressKey('Enter');
  check('Enter commits formula', !g.ctl.editing());
  check.eq('A1 evaluates =B2+B7 to 15', g.ctl.book.cell(0, 0, 0).v, 15);

  //  formula bar click-to-ref + Shift+click range extension: =SUM(B2:B4)
  g.clickCell(0, 2); // C1
  g.fxIn.focus();
  g.typeIn('=SUM(');
  g.clickCell(1, 1); // B2
  check('formula bar keeps focus on click-to-ref', document.activeElement === g.fxIn && g.ctl.editing());
  check.eq('formula bar inserts B2', g.fxIn.value, '=SUM(B2');
  g.clickCell(3, 1, { shiftKey: true }); // Shift+click B4
  check.eq('Shift+click extends to B2:B4', g.fxIn.value, '=SUM(B2:B4');
  g.typeIn(')');
  //  clicking another cell after completed formula commits it and selects the new cell
  g.clickCell(0, 3); // D1
  check('clicking cell after completed formula commits and moves', !g.ctl.editing() && g.at.textContent === 'D1');
  check.eq('C1 evaluates =SUM(B2:B4) to 60', g.ctl.book.cell(0, 0, 2).v, 60);

  //  drag across B2..B4 while editing =SUM( in inline editor
  g.clickCell(0, 3); // D1
  g.typeIn('=SUM(');
  g.pointerDown(1, 1);
  g.pointerMove(3, 1);
  g.pointerUp();
  check.eq('dragging across cells inserts range B2:B4', g.ed.value, '=SUM(B2:B4');
  g.typeIn(')');
  g.pressKey('Enter');
  check.eq('D1 evaluates dragged range to 60', g.ctl.book.cell(0, 0, 3).v, 60);

  //  clicking active cell itself does not abort formula entry
  g.clickCell(0, 4); // E1
  g.typeIn('=');
  g.clickCell(0, 4); // E1 itself
  check('clicking active cell keeps formula entry open', g.ctl.editing() && g.ed.value === '=');
  g.pressKey('Escape');

  g.ctl.destroy();
}

console.log('==> Ctrl+Z undo and redo in view.js');
{
  const g = setup();
  g.clickCell(0, 0);
  g.typeIn('10');
  g.pressKey('Enter');
  g.clickCell(0, 1);
  g.typeIn('=A1*3');
  g.pressKey('Enter');
  check.eq('B1 starts with =A1*3 -> 30', g.ctl.book.cell(0, 0, 1).v, 30);

  //  Delete on an empty cell must not push a phantom undo entry
  g.clickCell(5, 5);
  const histBefore = g.ctl.book.history.length;
  g.pressKey('Delete');
  check.eq('Delete on empty cell adds no undo step', g.ctl.book.history.length, histBefore);

  //  Accidental direct typing over formula cell B1: Ctrl+Z restores formula while editing
  g.clickCell(0, 1);
  g.typeIn('oops');
  check.eq('typing replaces B1 in open editor', g.ed.value, 'oops');
  g.pressKey('z', { ctrlKey: true });
  check.eq('Ctrl+Z while editing restores =A1*3', g.ed.value, '=A1*3');
  g.pressKey('Escape');

  //  Accidental Delete of formula cell B1 (still selected after Escape): Ctrl+Z restores formula and value
  g.pressKey('Delete');
  check('B1 cleared by Delete', g.ctl.book.cell(0, 0, 1).f === null && g.ctl.book.cell(0, 0, 1).vt === null);
  g.pressKey('z', { ctrlKey: true });
  check.eq('Ctrl+Z restores cleared formula and value', g.ctl.book.input(0, 0, 1) + ':' + g.ctl.book.cell(0, 0, 1).v, '=A1*3:30');

  //  Ctrl+Y redoes clear; focusing formula bar fxIn and pressing Ctrl+Z still undoes the sheet clear
  g.pressKey('y', { ctrlKey: true });
  check('Ctrl+Y redoes clear', g.ctl.book.cell(0, 0, 1).vt === null);
  g.fxIn.focus();
  g.pressKey('z', { ctrlKey: true });
  check.eq('Ctrl+Z from focused unchanged formula bar undoes sheet clear', g.ctl.book.input(0, 0, 1) + ':' + g.ctl.book.cell(0, 0, 1).v, '=A1*3:30');
  check.eq('formula bar shows restored formula after undo', g.fxIn.value, '=A1*3');

  //  Ctrl+Shift+Z redoes, and Ctrl+Z from toolbar button (inside host, outside scroll) still undoes
  g.pressKey('z', { ctrlKey: true, shiftKey: true });
  check('Ctrl+Shift+Z redoes clear', g.ctl.book.cell(0, 0, 1).vt === null);
  const firstBtn = g.bar.querySelector('button');
  firstBtn.focus();
  g.pressKey('z', { ctrlKey: true });
  check.eq('Ctrl+Z from toolbar inside host undoes clear', g.ctl.book.input(0, 0, 1) + ':' + g.ctl.book.cell(0, 0, 1).v, '=A1*3:30');

  g.ctl.destroy();
}

check.done();
