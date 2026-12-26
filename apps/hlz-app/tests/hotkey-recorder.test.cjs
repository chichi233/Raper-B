// 运行：node --test src/apps/hlz-app/tests/hotkey-recorder.test.cjs（仅 Node 内置模块）
// 只用薄 DOM 桩驱动真实 app.js / i18n.js；不启动 Tauri，也不注册真实系统热键。
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const ui = path.resolve(__dirname, "..", "ui");

function element() {
  const listeners = {};
  const classes = new Set();
  const attrs = {};
  return {
    textContent: "", innerHTML: "", value: "", checked: false, disabled: false, options: [],
    dataset: {}, style: {}, scrollTop: 0,
    classList: { add: (...xs) => xs.forEach((x) => classes.add(x)), remove: (...xs) => xs.forEach((x) => classes.delete(x)), toggle: (x, on) => (on == null ? classes.has(x) ? classes.delete(x) : classes.add(x) : on ? classes.add(x) : classes.delete(x)), contains: (x) => classes.has(x) },
    addEventListener: (type, fn) => ((listeners[type] ||= []).push(fn)),
    removeEventListener: (type, fn) => (listeners[type] = (listeners[type] || []).filter((x) => x !== fn)),
    dispatch: (type, ev) => (listeners[type] || []).slice().map((fn) => fn(ev)),
    setAttribute: (k, v) => (attrs[k] = String(v)),
    getAttribute: (k) => attrs[k] ?? null,
    hasAttribute: (k) => Object.hasOwn(attrs, k),
    closest: () => null, focus() {}, appendChild(o) { this.options.push(o); }, querySelectorAll: () => [],
    offsetWidth: 0,
  };
}

function harness(t, impl) {
  const html = fs.readFileSync(path.join(ui, "index.html"), "utf8");
  const ids = new Map();
  for (const m of html.matchAll(/\bid="([^"]+)"/g)) ids.set(m[1], element());
  const docListeners = {};
  const document = {
    readyState: "complete", title: "",
    documentElement: { lang: "zh-CN", dataset: {}, classList: element().classList },
    body: { ...element(), querySelectorAll: () => [] },
    getElementById: (id) => ids.get(id) || null,
    querySelector: () => element(),
    querySelectorAll: () => [],
    createElement: () => element(),
    addEventListener: (type, fn) => ((docListeners[type] ||= []).push(fn)),
    createTreeWalker: () => ({ nextNode: () => null }),
  };
  const storage = new Map();
  const window = {
    document, __TAURI__: { core: { invoke: (cmd, args) => Promise.resolve(impl(cmd, args || {})) } },
    addEventListener() {}, removeEventListener() {}, setTimeout,
    localStorage: { getItem: (k) => storage.get(k) ?? null, setItem: (k, v) => storage.set(k, String(v)) },
  };
  window.window = window;
  const context = vm.createContext({
    window, document, Node: { TEXT_NODE: 3, ELEMENT_NODE: 1 },
    NodeFilter: { SHOW_TEXT: 4 }, MutationObserver: class { observe() {} takeRecords() { return []; } },
    localStorage: window.localStorage, getComputedStyle: () => ({}),
    setTimeout, clearTimeout, setInterval: () => 0, clearInterval() {}, console,
  });
  vm.runInContext(fs.readFileSync(path.join(ui, "i18n.js"), "utf8"), context, { filename: "i18n.js" });
  vm.runInContext(fs.readFileSync(path.join(ui, "app.js"), "utf8"), context, { filename: "app.js" });
  window.addEventListener = (type, fn) => ((docListeners[type] ||= []).push(fn));
  window.removeEventListener = (type, fn) => (docListeners[type] = (docListeners[type] || []).filter((x) => x !== fn));
  const dispatch = (type, init) => {
    const event = { key: "", code: "", ctrlKey: false, shiftKey: false, altKey: false, metaKey: false, repeat: false, preventDefault() {}, stopPropagation() {}, ...init };
    for (const fn of (docListeners[type] || []).slice()) fn(event);
  };
  const flush = async () => { await new Promise((r) => setImmediate(r)); await new Promise((r) => setImmediate(r)); };
  return { ids, dispatch, flush, window };
}

function settingsImpl(saved) {
  let state = { hotkey: "rctrl", translate: { hotkey: "rshift", enabled: true } };
  return (cmd, args) => {
    if (cmd === "get_settings") return { settings: structuredClone(state), paths: {}, version: "0.1.0" };
    if (cmd === "get_state") return { running: false, paused: true };
    if (cmd === "set_appearance") return { style: "dark", native: false };
    if (cmd === "validate_hotkey") {
      const p = args.raw.split("+");
      const mods = ["ctrl", "shift", "alt", "win"];
      const singles = ["lctrl", "rctrl", "lshift", "rshift", "lalt", "ralt"];
      if (p.length === 1 && singles.includes(p[0])) return p[0];
      const keys = p.filter((x) => !mods.includes(x));
      const names = ["semicolon", "equals", "comma", "minus", "period", "slash", "backquote", "bracketleft", "backslash", "bracketright", "quote", "space"];
      if (keys.length !== 1 || !(/^f([1-9]|1\d|2[0-4])$/.test(keys[0]) || /^[a-z0-9]$/.test(keys[0]) || names.includes(keys[0]))) throw new Error("无法识别的热键 " + args.raw);
      const order = mods.filter((x) => p.includes(x));
      return [...order, keys[0]].join("+");
    }
    if (cmd === "save_settings") {
      saved.push(structuredClone(args.settings));
      state = { ...state, ...args.settings, translate: { ...state.translate, ...(args.settings.translate || {}) } };
      return { saved: true };
    }
    return {};
  };
}

test("常规热键：单侧修饰键松开保存，不影响翻译热键", async (t) => {
  for (const [code, key, want] of [["ShiftLeft", "Shift", "lshift"], ["ShiftRight", "Shift", "rshift"], ["ControlLeft", "Control", "lctrl"], ["ControlRight", "Control", "rctrl"], ["AltLeft", "Alt", "lalt"], ["AltRight", "AltGraph", "ralt"]]) {
    const saved = [];
    const h = harness(t, settingsImpl(saved));
    await h.flush();
    h.ids.get("hotkey-modal").classList.add("hidden");
    h.ids.get("btn-record-hotkey").onclick();
    h.dispatch("keydown", { key, code });
    h.dispatch("keydown", { key, code, repeat: true }); // 自动重复不重复登记
    await h.flush();
    assert.equal(saved.length, 0, "按住未松之前不能提交");
    assert.match(h.ids.get("hotkey-modal-view").textContent, /松开即设为快捷键/);
    h.dispatch("keyup", { key, code });
    await h.flush();
    assert.deepEqual(saved, [{ hotkey: want }]);
    assert.equal(h.ids.get("hotkey-display").textContent, { lshift: "左 Shift", rshift: "右 Shift", lctrl: "左 Ctrl", rctrl: "右 Ctrl", lalt: "左 Alt", ralt: "右 Alt" }[want]);
    assert.equal(h.ids.get("hotkey-modal").classList.contains("hidden"), true);
    assert.equal(h.ids.get("hotkey-modal").classList.contains("hidden"), true, "保存成功后应关闭录入弹窗");
  }
});

test("常规热键：组合键保留单个主键、记录实际键位、三键与 Win 也支持", async (t) => {
  for (const [want, key, code, mods] of [
    ["ctrl+shift+f9", "F9", "F9", { ctrlKey: true, shiftKey: true }],
    ["shift+1", "!", "Digit1", { shiftKey: true }],
    ["alt+a", "a", "KeyA", { altKey: true }],
    ["win+minus", "-", "Minus", { metaKey: true }],
    ["ctrl+shift+alt+z", "Z", "KeyZ", { ctrlKey: true, shiftKey: true, altKey: true }],
  ]) {
    const saved = [];
    const h = harness(t, settingsImpl(saved));
    await h.flush();
    h.ids.get("btn-record-hotkey").onclick();
    h.dispatch("keydown", { key, code, ...mods });
    await h.flush();
    assert.deepEqual(saved, [{ hotkey: want }]);
  }
});

test("常规热键：按住多个修饰键、松手不提交半成品；下一个有效组合可继续", async (t) => {
  const saved = [];
  const h = harness(t, settingsImpl(saved));
  await h.flush();
  h.ids.get("btn-record-hotkey").onclick();
  h.dispatch("keydown", { key: "Control", code: "ControlLeft" });
  h.dispatch("keydown", { key: "Shift", code: "ShiftLeft" });
  assert.equal(h.ids.get("hotkey-modal-view").textContent, "按住组合键，再按一个主键…");
  h.dispatch("keyup", { key: "Shift", code: "ShiftLeft" });
  assert.equal(h.ids.get("hotkey-modal-view").textContent, "按住组合键，再按一个主键…", "仍按着 Ctrl，不把 Ctrl 当最终单键");
  h.dispatch("keyup", { key: "Control", code: "ControlLeft" });
  assert.equal(h.ids.get("hotkey-modal-view").textContent, "等待按键…");
  await h.flush();
  assert.equal(saved.length, 0);
  h.dispatch("keydown", { key: "a", code: "KeyA" });
  await h.flush();
  assert.deepEqual(saved, [{ hotkey: "a" }]);
});

test("常规热键：校验失败可重新按；Esc 取消不写设置", async (t) => {
  const saved = [];
  const impl = settingsImpl(saved);
  const h = harness(t, (cmd, args) => { if (cmd === "validate_hotkey" && args.raw === "ctrl+shift+f9") throw new Error("占用"); return impl(cmd, args); });
  await h.flush();
  h.ids.get("btn-record-hotkey").onclick();
    h.dispatch("keydown", { key: "F9", code: "F9", ctrlKey: true, shiftKey: true });
    await h.flush();
    assert.match(h.ids.get("hotkey-modal-view").textContent, /^不可用：占用/);
    assert.equal(saved.length, 0);
    assert.equal(h.ids.get("hotkey-modal").classList.contains("hidden"), false);
  h.dispatch("keydown", { key: "F10", code: "F10" });
  await h.flush();
  assert.deepEqual(saved, [{ hotkey: "f10" }]);
  assert.match(h.ids.get("toast").textContent, /快捷键已改为 F10/);
  h.ids.get("btn-record-hotkey").onclick();
  h.dispatch("keydown", { key: "Escape", code: "Escape" });
  await h.flush();
  assert.equal(saved.length, 1, "Esc 仅关闭弹窗");
});

test("翻译热键保持原规则：只收单键，修饰键区分左右，右 Alt 不依赖 AltGraph", async (t) => {
  const saved = [];
  const h = harness(t, settingsImpl(saved));
  await h.flush();
  h.ids.get("btn-record-tr-hotkey").onclick();
  h.dispatch("keydown", { key: "Alt", code: "AltRight" });
  await h.flush();
  assert.deepEqual(saved, [{ translate: { hotkey: "ralt" } }]);
  assert.match(h.ids.get("toast").textContent, /翻译热键已改为 右 Alt/);
  h.ids.get("btn-record-tr-hotkey").onclick();
  h.dispatch("keydown", { key: "Shift", code: "ShiftRight" });
  await h.flush();
  assert.equal(saved.length, 2, "热键保存后可重新录入翻译键");
  h.dispatch("keydown", { key: "Escape", code: "Escape" }); // 桩不一定自动关闭，确保下次起点明确
  h.ids.get("hotkey-modal").classList.add("hidden");
  h.ids.get("btn-record-tr-hotkey").onclick();
  h.dispatch("keydown", { key: "a", code: "KeyA", ctrlKey: true });
  assert.equal(saved.length, 2, "带 Ctrl 的键不作为翻译单键被保存");
  assert.match(h.ids.get("hotkey-modal-view").textContent, /用一个单键/);
});

test("热键弹窗与录入提示已覆盖英文翻译", () => {
  // 同一份真实 i18n.js 的 setLang/API，只验证运行时 tr 输出。
  const ctx = vm.createContext({
    window: {}, document: { readyState: "loading", documentElement: {}, addEventListener() {} },
    addEventListener() {}, console,
    Node: { TEXT_NODE: 3, ELEMENT_NODE: 1 }, NodeFilter: { SHOW_TEXT: 4 },
    MutationObserver: class { observe() {} takeRecords() { return []; } },
  });
  vm.runInContext(fs.readFileSync(path.join(ui, "i18n.js"), "utf8"), ctx);
  const t = ctx.window.HLZ_I18N.t;
  ctx.window.HLZ_I18N.setLang("en");
  for (const cn of ["按住组合键，再按一个主键…", "直接按下想用的组合键（如 Ctrl + Shift + F9），或单独按一下左 / 右 Ctrl、Shift、Alt；按 Esc 取消。", "左 Alt", "空格", "回车", "退格"]) {
    assert.notEqual(t(cn), cn, "应当有英文译文：" + cn);
  }
  assert.equal(t("右 Ctrl（松开即设为快捷键；继续按其他键可组成组合键）"), "Right Ctrl (release to set, or keep holding and press another key to form a combo)");
  for (const cn of ["左 Ctrl", "右 Shift", "右 Alt", "左 Alt", "空格"]) {
    assert.match(t("翻译热键已改为 " + cn), /^Translation hotkey changed to [A-Za-z ]+$/);
  }
});
