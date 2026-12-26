/* 话痨熊设置界面前端：通过 window.__TAURI__.core.invoke 调用 Rust 命令桥。
   设计原则：即改即存（没有保存按钮）、每个页面只做一件事、选中态只用一种强调色。 */
(function () {
  "use strict";
  const T = window.__TAURI__;
  const invoke = (cmd, args) => T.core.invoke(cmd, args || {});
  const $ = (id) => document.getElementById(id);
  const esc = (s) => String(s == null ? "" : s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

  let toastTimer = null;
  function toast(msg, isErr) {
    const el = $("toast");
    el.textContent = msg;
    el.classList.toggle("err", !!isErr);
    el.classList.add("show");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.remove("show"), 2800);
  }
  async function safe(fn, okMsg) {
    try {
      const r = await fn();
      if (okMsg) toast(okMsg);
      return r;
    } catch (e) {
      toast(String(e && e.message ? e.message : e), true);
      return undefined;
    }
  }
  const errText = (e) => String(e && e.message ? e.message : e);
  // 原生 confirm 不经过 DOM，必须在弹框前自己按当前界面语言转一次。
  const trMsg = (s) => (window.HLZ_I18N ? window.HLZ_I18N.t(s) : s);
  const isEN = () => !!(window.HLZ_I18N && window.HLZ_I18N.isEN());

  let resCheckTimer = null;
  function resCheck(msg, isErr, holdMs) {
    const el = $("res-check");
    if (!el) return;
    clearTimeout(resCheckTimer);
    el.textContent = msg || "";
    el.classList.toggle("err", !!isErr);
    if (!msg) { el.classList.remove("show"); return; }
    // 强制回流后再加 show，保证连续点击也能重新淡入
    el.classList.remove("show");
    void el.offsetWidth;
    el.classList.add("show");
    resCheckTimer = setTimeout(() => el.classList.remove("show"), holdMs == null ? 2000 : holdMs);
  }

  let settings = {};
  let paths = {};
  let state = null;

  // ───────────── 导航 ─────────────
  const pageLoaders = {};
  const PAGES = ["general", "models", "history", "translate", "usage", "hotwords", "style", "about"];
  function gotoPage(name) {
    if (!PAGES.includes(name)) name = "general";
    document.querySelectorAll(".nav-item").forEach((b) => {
      const on = b.dataset.page === name;
      b.classList.toggle("active", on);
      if (on) b.setAttribute("aria-current", "page"); else b.removeAttribute("aria-current");
    });
    document.querySelectorAll(".page").forEach((p) => p.classList.toggle("active", p.id === "page-" + name));
    $("main").scrollTop = 0;
    if (pageLoaders[name]) pageLoaders[name]();
  }
  $("nav").addEventListener("click", (e) => {
    const btn = e.target.closest(".nav-item");
    if (btn) gotoPage(btn.dataset.page);
  });
  document.querySelector(".side-foot").addEventListener("click", (e) => {
    const btn = e.target.closest(".nav-item");
    if (btn) gotoPage(btn.dataset.page);
  });

  // ───────────── 界面材质 / 窗口 ─────────────
  // 三种材质：light 浅色（白亚克力）、dark 暗色（云母）、glass 玻璃（模糊）。
  // 原生材质由 Rust 的 set_appearance 套用并保存在 config.json 的 appearance 字段；
  // 本函数只负责界面配色、模式列表的选中态和本地缓存。
  const MATERIALS = ["light", "dark", "glass"];
  const MATERIAL_LABEL = { light: "浅色", dark: "暗色", glass: "玻璃" };
  let currentMaterial = "dark";

  function applyMaterial(style, native, material) {
    const m = MATERIALS.includes(style) ? style : "dark";
    currentMaterial = m;
    const root = document.documentElement;
    root.dataset.material = m;
    // 只有原生材质确认生效时才让底色透明；否则用该材质的纯色/渐变回退，保证文字可读。
    root.classList.toggle("vibrant", !!native);
    document.querySelectorAll("#mode-list .mode-row").forEach((b) => {
      b.setAttribute("aria-checked", b.dataset.material === m ? "true" : "false");
    });
    try { localStorage.setItem("hlz-material", m); } catch (e) {}
    return material || "";
  }

  async function switchMaterial(style, save) {
    try {
      const r = await invoke("set_appearance", { style, save: !!save });
      const applied = applyMaterial(r.style || style, r.native, r.material);
      if (r.error) toast(r.error, true);
      else if (save) toast("已切换为" + MATERIAL_LABEL[r.style || style] + "模式");
      return r;
    } catch (e) {
      // 非 Tauri 环境（例如浏览器预览）只换配色，界面照常可用。
      applyMaterial(style, false);
      if (save) toast("已切换为" + MATERIAL_LABEL[style] + "模式（预览）");
      return null;
    }
  }
  applyMaterial(localStorage.getItem("hlz-material") || "dark", false);
  $("mode-list").addEventListener("click", (e) => {
    const b = e.target.closest(".mode-row");
    if (!b || b.dataset.material === currentMaterial) return;
    switchMaterial(b.dataset.material, true);
  });

  // 自绘窗口按钮：最小化 / 最大化·还原 / 关闭到托盘（与旧行为一致，不退出听写）。
  async function syncMaximized() {
    try {
      const max = await invoke("win_is_maximized");
      document.documentElement.classList.toggle("is-maximized", !!max);
      $("btn-max").title = max ? "还原" : "最大化";
      $("btn-max").setAttribute("aria-label", max ? "还原" : "最大化");
    } catch (e) {}
  }
  $("btn-min").onclick = () => invoke("win_minimize");
  $("btn-max").onclick = () => { invoke("win_toggle_maximize").then(() => setTimeout(syncMaximized, 60)); };
  $("btn-close").onclick = () => invoke("hide_window");
  if (T.event && T.event.listen) T.event.listen("tauri://resize", () => { setTimeout(syncMaximized, 60); });
  window.addEventListener("resize", () => { setTimeout(syncMaximized, 80); });

  // ───────────── 设置保存 ─────────────
  async function patchSettings(patch) {
    const r = await invoke("save_settings", { settings: patch });
    settings = (await invoke("get_settings")).settings;
    return r;
  }
  async function savePatch(patch, okMsg) {
    const r = await safe(() => patchSettings(patch), okMsg || "已保存");
    if (r) refreshStateSoon();
    return r;
  }

  // ───────────── 状态轮询 ─────────────
  const PHASE_LABEL = { idle: "待命", recording: "正在听…", finalizing: "收尾中…", transcribing: "识别中…", ready: "已识别", delivering: "上字中…", stopped: "未运行" };
  let lastState = null;
  let stateTimer = null;
  function refreshStateSoon() { clearTimeout(stateTimer); stateTimer = setTimeout(pollState, 120); }

  function genericSubtitle() {
    const hk = prettyHotkey(settings.hotkey) || "快捷键";
    return settings.hotkey_mode === "hold" ? "按住 " + hk + " 说话，松开就上字" : "按一下 " + hk + " 开始，再按一下结束并上字";
  }
  function renderRunningSubtitle() {
    const sub = $("gen-sub");
    if (!sub) return;
    if (state && state.running && state.phase && state.phase !== "idle" && state.phase !== "stopped") {
      sub.textContent = (PHASE_LABEL[state.phase] || state.phase) + "  ·  " + genericSubtitle();
    } else sub.textContent = genericSubtitle();
  }

  function setEngineUi(kind, title, detail) {
    $("engine-dot").className = "engine-dot " + kind;
    $("engine-title").textContent = title;
    $("engine-detail").textContent = detail;
  }

  async function pollState() {
    let s;
    try { s = await invoke("get_state"); } catch (e) { s = null; }
    if (!s) return;
    lastState = s;
    state = s;
    const banner = $("gen-banner");
    if (s.paused) {
      setEngineUi("warn", "听写已停用", "模型已从内存释放，打开右侧开关即可重新加载");
      banner.className = "banner warn";
      banner.textContent = "听写已停用，模型已从内存释放。打开下方「听写开关」即可重新加载。";
    } else if (s.running) {
      setEngineUi("ok", "听写就绪 · " + (PHASE_LABEL[s.phase] || s.phase || "待命"), "按 " + (prettyHotkey(s.hotkey || settings.hotkey) || "快捷键") + " 随时说话");
      if (s.lastText) {
        banner.className = "banner";
        banner.textContent = "最近一次上字：" + s.lastText;
      } else banner.className = "banner hidden";
    } else if (s.message) {
      setEngineUi("err", "模型未加载", s.message);
      banner.className = "banner err";
      banner.textContent = "听写启动失败：" + s.message;
    } else {
      const starting = s.engine === "starting";
      setEngineUi("warn", starting ? "正在加载模型…" : "正在连接核心…", starting ? "首次加载需要几秒钟，请稍候" : "正在唤起后台听写服务");
      banner.className = "banner hidden";
    }
    const sw = $("sw-enabled");
    // 开关：开启 = 听写启用（未暂停且核心在运行或尚未报错）；用户操作或键盘聚焦期间不覆盖
    if (document.activeElement !== sw && !sw.dataset.busy) {
      sw.checked = !s.paused && (s.running || !s.message || !!(s.engine === "starting" && !/已被其他|占用|失败/.test(s.message || "")));
    }
    renderRunningSubtitle();
  }
  setInterval(pollState, 600);

  // ───────────── 常规页 ─────────────
  function prettyHotkey(hk) {
    if (!hk) return "";
    return String(hk).split("+").map((p) => {
      const k = p.trim(); if (!k) return "";
      if (k.length === 1) return k.toUpperCase();
      if (/^f\d{1,2}$/i.test(k)) return k.toUpperCase();
      const map = { ctrl: "Ctrl", shift: "Shift", alt: "Alt", win: "Win", lctrl: "左 Ctrl", rctrl: "右 Ctrl", lshift: "左 Shift", rshift: "右 Shift", lalt: "左 Alt", ralt: "右 Alt", space: "空格", enter: "回车", tab: "Tab", esc: "Esc", backspace: "退格", delete: "Delete", insert: "Insert", home: "Home", end: "End", pageup: "PgUp", pagedown: "PgDn", up: "↑", down: "↓", left: "←", right: "→" };
      return map[k.toLowerCase()] || k.charAt(0).toUpperCase() + k.slice(1);
    }).filter(Boolean).join(" + ");
  }
  function setSelectValue(sel, value) {
    if (![...sel.options].some((o) => o.value === value)) {
      const o = document.createElement("option"); o.value = value; o.textContent = value; sel.appendChild(o);
    }
    sel.value = value;
  }
  // 界面语言：中文 / English。显示文案由 i18n.js 的翻译层接管；这里只同步语言状态并让整棵树重译。
  function applyUiLanguage(lang) {
    const v = lang === "en" ? "en" : "zh";
    if (window.HLZ_I18N) window.HLZ_I18N.setLang(v);
    else document.documentElement.lang = v === "en" ? "en" : "zh-CN";
  }

  function renderSettings() {
    const s = settings;
    applyUiLanguage(s.ui_language);
    $("hotkey-display").textContent = prettyHotkey(s.hotkey) || "未设置";
    document.querySelectorAll("#seg-hotkey-mode button").forEach((b) => b.classList.toggle("on", b.dataset.v === s.hotkey_mode));
    // 仅保留 短句(type) / 长句(clipboard)；旧配置里的 print 等值按短句显示
    const shownInject = s.inject === "clipboard" ? "clipboard" : "type";
    document.querySelectorAll("#seg-inject button").forEach((b) => b.classList.toggle("on", b.dataset.v === shownInject));
    const uiLang = $("sel-ui-language");
    if (uiLang) uiLang.value = s.ui_language === "en" ? "en" : "zh";
    const langSel = $("sel-language");
    if (![...langSel.options].some((o) => o.value === s.language)) {
      const o = document.createElement("option"); o.value = s.language; o.textContent = s.language; langSel.appendChild(o);
    }
    langSel.value = s.language || "Chinese";
    $("sw-overlay").checked = !!s.overlay;
    $("rg-margin").value = s.overlay_margin == null ? 96 : s.overlay_margin;
    $("margin-val").textContent = (s.overlay_margin == null ? 96 : s.overlay_margin) + " px";
    $("sw-mute").checked = !!(s.mute && s.mute.enabled);
    $("sw-agc").checked = s.agc !== false;
    $("sw-sound").checked = s.sound_enabled !== false;
    $("sound-box").classList.toggle("hidden", s.sound_enabled === false);
    $("sound-start").value = (s.sound && s.sound.start) || "";
    $("sound-finish").value = (s.sound && s.sound.finish) || "";
    const keep = $("sel-history-keep");
    const KEEP_LEGACY = { forever: "permanent", "30": "30d", "7": "7d", "1": "24h" };
    let keepV = String(s.history_keep == null ? "permanent" : s.history_keep);
    if (KEEP_LEGACY[keepV]) keepV = KEEP_LEGACY[keepV];
    if (![...keep.options].some((o) => o.value === keepV)) keepV = "permanent";
    keep.value = keepV;
    const tr = s.translate || {};
    $("tr-enabled").checked = !!tr.enabled;
    setSelectValue($("tr-lang"), tr.target || "英语");
    $("tr-endpoint").value = tr.endpoint || "";
    $("tr-model").value = tr.model || "";
    $("tr-hotkey-display").textContent = prettyTranslateKey(tr.hotkey || "rshift");
    $("ab-version").textContent = "v" + (window.__hlzVersion || "1.0.1");
    renderRunningSubtitle();
  }
  $("sw-enabled").addEventListener("change", async (e) => {
    const sw = e.target; sw.dataset.busy = "1";
    const wantEnable = sw.checked;
    await safe(() => invoke("set_paused", { paused: !wantEnable }));
    delete sw.dataset.busy;
    refreshStateSoon();
  });
  $("seg-hotkey-mode").addEventListener("click", (e) => {
    const b = e.target.closest("button"); if (!b) return;
    const v = b.dataset.v;
    if (v === settings.hotkey_mode) return;
    savePatch({ hotkey_mode: v }, v === "hold" ? "已切换为按住说话，热键立即生效" : "已切换为点击开始 / 结束，热键立即生效").then(() => { renderSettings(); pollState(); });
  });
  $("seg-inject").addEventListener("click", (e) => {
    const b = e.target.closest("button"); if (!b) return;
    if (b.dataset.v === (settings.inject === "clipboard" ? "clipboard" : "type")) return;
    savePatch({ inject: b.dataset.v }, "输出风格已保存并重载").then(renderSettings);
  });
  $("sel-language").addEventListener("change", (e) => savePatch({ language: e.target.value }, "识别语言已保存").then(renderSettings));
  $("sel-ui-language").addEventListener("change", (e) => {
    const lang = e.target.value === "en" ? "en" : "zh";
    applyUiLanguage(lang); // 先切显示语言，保存失败的轻提示也按新语言显示
    savePatch({ ui_language: lang }, lang === "en" ? "界面语言已设为 English" : "界面语言已设为中文").then(() => {
      renderSettings(); // 成功后按服务端返回的设置重绘；失败时用旧设置把语言切回去
    });
  });
  $("sw-overlay").addEventListener("change", (e) => savePatch({ overlay: e.target.checked }, e.target.checked ? "录音提示条已开启" : "录音提示条已关闭"));
  let marginTimer = null;
  $("rg-margin").addEventListener("input", (e) => {
    $("margin-val").textContent = e.target.value + " px";
    clearTimeout(marginTimer);
    marginTimer = setTimeout(() => savePatch({ overlay_margin: Number(e.target.value) }, "提示条边距已保存"), 450);
  });
  $("sw-mute").addEventListener("change", (e) => savePatch({ mute: { enabled: e.target.checked } }, "静音设置已保存"));
  $("sw-agc").addEventListener("change", (e) => savePatch({ agc: e.target.checked }, "录音增益设置已保存"));
  $("sw-sound").addEventListener("change", (e) => {
    $("sound-box").classList.toggle("hidden", !e.target.checked);
    savePatch({ sound_enabled: e.target.checked }, e.target.checked ? "音频提示音已开启，记得选好 WAV 文件" : "音频提示音已关闭");
  });
  function saveSound(which, value, okMsg) {
    const patch = { sound: {} }; patch.sound[which] = value;
    return savePatch(patch, okMsg).then((r) => { if (!r) renderSettings(); });
  }
  [["start", "sound-start", "btn-pick-start", "btn-test-start"], ["finish", "sound-finish", "btn-pick-finish", "btn-test-finish"]].forEach(([which, inputId, pickId, testId]) => {
    $(inputId).addEventListener("change", (e) => saveSound(which, e.target.value.trim(), "提示音已保存"));
    $(pickId).onclick = async () => {
      const path = await safe(() => invoke("pick_sound_file"));
      if (!path) return;
      $(inputId).value = path;
      saveSound(which, path, "已选择提示音并保存");
    };
    $(testId).onclick = async () => {
      const path = $(inputId).value.trim();
      if (!path) { toast("先选一个 WAV 文件", true); return; }
      const ok = await safe(() => invoke("preview_sound", { path }));
      if (ok === false) toast("放不出来：文件不存在或不是有效的 WAV", true);
      else if (ok) toast("正在试听…（再点一次可重新播放）");
    };
  });
  $("sel-history-keep").addEventListener("change", (e) => savePatch({ history_keep: e.target.value }, "历史保留期已保存，过期记录已清理").then((r) => { if (r) loadHistory(true); else renderSettings(); }));

  // ───────────── 热键录制 ─────────────
  let recording = false;
  const MOD_KEYS = new Set(["Control", "Shift", "Alt", "Meta", "OS"]);
  const MOD_CODES = new Set(["ControlLeft", "ControlRight", "ShiftLeft", "ShiftRight", "AltLeft", "AltRight", "MetaLeft", "MetaRight", "OSLeft", "OSRight"]);
  const isModifierEvent = (e) => MOD_KEYS.has(e.key) || MOD_CODES.has(e.code);
  const SINGLE_MOD_KEYS = { ControlLeft: "lctrl", ControlRight: "rctrl", ShiftLeft: "lshift", ShiftRight: "rshift", AltLeft: "lalt", AltRight: "ralt" };
  let heldModCodes = new Set();
  let pendingSingleMod = null;
  let multiModCombo = false;
  let recorderBusy = false;
  // 录键以实际键位为准：Shift+1 应记成 shift+1，不能按字符记成 shift+!。
  const CODE_KEY_NAMES = { Space: "space", Enter: "enter", NumpadEnter: "enter", Tab: "tab", Backspace: "backspace", Delete: "delete", Insert: "insert", Home: "home", End: "end", PageUp: "pageup", PageDown: "pagedown", ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down", CapsLock: "capslock", Semicolon: "semicolon", Equal: "equals", Comma: "comma", Minus: "minus", Period: "period", Slash: "slash", Backquote: "backquote", BracketLeft: "bracketleft", Backslash: "backslash", BracketRight: "bracketright", Quote: "quote" };
  const KEY_ALIASES = { escape: "esc", " ": "space", "`": "backquote", "-": "minus", "=": "equals", "[": "bracketleft", "]": "bracketright", "\\": "backslash", ";": "semicolon", "'": "quote", ",": "comma", ".": "period", "/": "slash", arrowleft: "left", arrowright: "right", arrowup: "up", arrowdown: "down" };
  function keyNameFromEvent(e) {
    const code = e.code || "";
    let m = /^Key([A-Z])$/.exec(code); if (m) return m[1].toLowerCase();
    m = /^Digit([0-9])$/.exec(code); if (m) return m[1];
    m = /^F([1-9]|1[0-9]|2[0-4])$/.exec(code); if (m) return "f" + m[1];
    if (CODE_KEY_NAMES[code]) return CODE_KEY_NAMES[code];
    // 只有没有物理键位的调用方才回退到 key 字符。
    const k = typeof e.key === "string" ? e.key : "";
    if (!k) return "";
    const lower = k.toLowerCase();
    return KEY_ALIASES[lower] || lower;
  }
  function comboFromEvent(e) {
    const mods = [];
    if (e.ctrlKey) mods.push("ctrl");
    if (e.shiftKey) mods.push("shift");
    if (e.altKey) mods.push("alt");
    if (e.metaKey) mods.push("win");
    return mods.concat([keyNameFromEvent(e)]).join("+");
  }
  let recordTarget = "main";
  const TR_KEYS = { rshift: "右 Shift", lshift: "左 Shift", rctrl: "右 Ctrl", lctrl: "左 Ctrl", ralt: "右 Alt" };
  function prettyTranslateKey(hk) {
    const k = String(hk || "rshift").toLowerCase();
    return TR_KEYS[k] || prettyHotkey(k);
  }
  // 翻译热键只认单个键：修饰键按左右位置区分（右 Shift 等），其余键不允许叠加 Ctrl / Alt / Win。
  function translateKeyName(e) {
    const code = e.code || "";
    const modMap = { ShiftLeft: "lshift", ShiftRight: "rshift", ControlLeft: "lctrl", ControlRight: "rctrl", AltLeft: "alt", AltRight: "ralt" };
    // 右 Alt 在浏览器里可能报 AltGraph；以键位为准才能收到右 Alt 单键。
    if (isModifierEvent(e)) return modMap[code] || null;
    if (e.ctrlKey || e.altKey || e.metaKey) return "combo";
    let m = /^Key([A-Z])$/.exec(code); if (m) return m[1].toLowerCase();
    m = /^Digit([0-9])$/.exec(code); if (m) return m[1];
    m = /^F([1-9]|1[0-9]|2[0-4])$/.exec(code); if (m) return "f" + m[1];
    const map = { Space: "space", Enter: "enter", NumpadEnter: "enter", Tab: "tab", Backspace: "backspace", Delete: "delete", Insert: "insert", Home: "home", End: "end", PageUp: "pageup", PageDown: "pagedown", ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down", CapsLock: "capslock", Semicolon: "semicolon", Equal: "equals", Comma: "comma", Minus: "minus", Period: "period", Slash: "slash", Backquote: "backquote", BracketLeft: "bracketleft", Backslash: "backslash", BracketRight: "bracketright", Quote: "quote" };
    return map[code] || (e.key.length === 1 && /[a-z0-9]/i.test(e.key) ? e.key.toLowerCase() : null);
  }
  function openRecorder(target) {
    recordTarget = target || "main";
    recording = true;
    heldModCodes = new Set(); pendingSingleMod = null; multiModCombo = false; recorderBusy = false;
    $("hotkey-modal-title").textContent = recordTarget === "translate" ? "录制翻译热键" : "录制快捷键";
    $("hotkey-modal-view").textContent = recordTarget === "translate" ? "按下想用作翻译的单个键…" : "等待按键…";
    $("hotkey-modal").classList.remove("hidden");
    window.addEventListener("keydown", onRecordKey, true);
    window.addEventListener("keyup", onRecordKeyUp, true);
  }
  function closeRecorder() {
    recording = false;
    heldModCodes.clear(); pendingSingleMod = null; multiModCombo = false; recorderBusy = false;
    $("hotkey-modal").classList.add("hidden");
    window.removeEventListener("keydown", onRecordKey, true);
    window.removeEventListener("keyup", onRecordKeyUp, true);
  }
  async function onRecordKey(e) {
    e.preventDefault(); e.stopPropagation();
    if (e.key === "Escape") { closeRecorder(); return; }
    if (recordTarget === "translate") {
      const name = translateKeyName(e);
      if (name === "combo") { $("hotkey-modal-view").textContent = "用一个单键就好，不要加 Ctrl / Alt / Win"; return; }
      if (!name) { $("hotkey-modal-view").textContent = "这个键不支持，换一个（推荐右 Shift 或 F9）"; return; }
      $("hotkey-modal-view").textContent = prettyTranslateKey(name);
      try {
        const r = await patchSettings({ translate: { hotkey: name } });
        closeRecorder(); renderSettings();
        toast("翻译热键已改为 " + prettyTranslateKey(name) + (r.reloaded ? "，已生效" : ""));
      } catch (err) { $("hotkey-modal-view").textContent = "不可用：" + errText(err); }
      return;
    }
    if (recorderBusy) return;
    if (isModifierEvent(e)) {
      if (!e.repeat) {
        heldModCodes.add(e.code);
        if (heldModCodes.size === 1) {
          pendingSingleMod = SINGLE_MOD_KEYS[e.code] || null;
          multiModCombo = false;
        } else {
          pendingSingleMod = null;
          multiModCombo = true;
        }
      }
      $("hotkey-modal-view").textContent = pendingSingleMod
        ? prettyHotkey(pendingSingleMod) + "（松开即设为快捷键；继续按其他键可组成组合键）"
        : multiModCombo ? "按住组合键，再按一个主键…" : "等待按键…";
      return;
    }
    heldModCodes.clear(); pendingSingleMod = null; multiModCombo = false; recorderBusy = true;
    const combo = comboFromEvent(e);
    $("hotkey-modal-view").textContent = prettyHotkey(combo);
    try {
      const normalized = await invoke("validate_hotkey", { raw: combo });
      const r = await patchSettings({ hotkey: normalized });
      closeRecorder();
      renderSettings(); pollState();
      toast("快捷键已改为 " + prettyHotkey(normalized) + (r.reloaded ? "，已生效" : ""));
    } catch (err) {
      recorderBusy = false;
      $("hotkey-modal-view").textContent = "不可用：" + errText(err);
    }
  }
  function onRecordKeyUp(e) {
    if (recordTarget !== "main" || !isModifierEvent(e)) return;
    e.preventDefault(); e.stopPropagation();
    if (recorderBusy) return;
    heldModCodes.delete(e.code);
    if (pendingSingleMod && SINGLE_MOD_KEYS[e.code] === pendingSingleMod && heldModCodes.size === 0) {
      const chosen = pendingSingleMod;
      pendingSingleMod = null; recorderBusy = true;
      $("hotkey-modal-view").textContent = prettyHotkey(chosen);
      (async () => {
        try {
          const normalized = await invoke("validate_hotkey", { raw: chosen });
          const r = await patchSettings({ hotkey: normalized });
          closeRecorder(); renderSettings(); pollState();
          toast("快捷键已改为 " + prettyHotkey(normalized) + (r.reloaded ? "，已生效" : ""));
        } catch (err) {
          recorderBusy = false;
          $("hotkey-modal-view").textContent = "不可用：" + errText(err);
        }
      })();
      return;
    }
    if (multiModCombo) {
      pendingSingleMod = null;
      if (heldModCodes.size === 0) {
        multiModCombo = false;
        $("hotkey-modal-view").textContent = "等待按键…";
      }
    }
  }
  $("btn-record-hotkey").onclick = () => openRecorder("main");
  $("btn-record-tr-hotkey").onclick = () => openRecorder("translate");
  $("hotkey-modal").addEventListener("click", (e) => { if (e.target.id === "hotkey-modal") closeRecorder(); });

  // ───────────── 词典 ─────────────
  let hotwords = [];
  const HW_MAX = 40;
  async function loadHotwords() {
    try {
      const r = await invoke("get_hotwords");
      hotwords = r.words || [];
    } catch (e) { hotwords = []; }
    renderHotwords();
  }
  function renderHotwords() {
    $("hw-count").textContent = hotwords.length + " / " + HW_MAX;
    $("hw-list").innerHTML = hotwords.map((w, i) =>
      `<div class="hw-item"><span class="hw-word" title="${esc(w)}">${esc(w)}</span><button class="hw-del" type="button" data-i="${i}" title="移除" aria-label="移除 ${esc(w)}">×</button></div>`).join("");
    $("hw-empty").classList.toggle("hidden", hotwords.length > 0);
    const full = hotwords.length >= HW_MAX;
    $("btn-hw-add").disabled = full;
    $("btn-hw-add").title = full ? "已达上限 " + HW_MAX + " 个" : "";
  }
  async function persistHotwords(words, okMsg) {
    try {
      const r = await invoke("save_hotwords", { words });
      hotwords = r.words || [];
      renderHotwords();
      if (r.dropped > 0) toast("已保存 " + hotwords.length + " 个；有 " + r.dropped + " 个被丢弃（重复、过长或超过 " + HW_MAX + " 个上限）", true);
      else if (okMsg) toast(okMsg);
    } catch (e) { toast(errText(e), true); }
  }
  function openHwModal() {
    if (hotwords.length >= HW_MAX) { toast("已达上限 " + HW_MAX + " 个，可先移除不用的词", true); return; }
    $("hw-input").value = "";
    $("hw-hint").textContent = "一次可添加多个，用逗号、顿号或分号隔开。当前 " + hotwords.length + " / " + HW_MAX + " 个。";
    $("hw-modal").classList.remove("hidden");
    setTimeout(() => $("hw-input").focus(), 30);
  }
  function closeHwModal() { $("hw-modal").classList.add("hidden"); }
  function submitHwModal() {
    const raw = $("hw-input").value.trim();
    if (!raw) { $("hw-input").focus(); return; }
    // 支持一次粘贴多个，用中文/英文逗号、顿号、分号或换行分隔
    const parts = raw.split(/[,，、;；\n]+/).map((s) => s.trim()).filter(Boolean);
    closeHwModal();
    persistHotwords(hotwords.concat(parts), "已加入热词");
  }
  $("btn-hw-add").onclick = openHwModal;
  $("hw-cancel").onclick = closeHwModal;
  $("hw-ok").onclick = submitHwModal;
  $("hw-modal").addEventListener("click", (e) => { if (e.target.id === "hw-modal") closeHwModal(); });
  $("hw-input").addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); submitHwModal(); } else if (e.key === "Escape") closeHwModal(); });
  $("hw-list").addEventListener("click", (e) => {
    const b = e.target.closest("button[data-i]"); if (!b) return;
    const i = Number(b.dataset.i);
    const next = hotwords.slice(); const removed = next.splice(i, 1)[0];
    persistHotwords(next, "已移除 " + removed);
  });
  $("btn-hw-import").onclick = () => $("hw-file").click();
  $("hw-file").addEventListener("change", async (e) => {
    const f = e.target.files[0]; e.target.value = ""; if (!f) return;
    try {
      const text = await f.text();
      let incoming = [];
      const trimmed = text.trim();
      if (trimmed.startsWith("[") || trimmed.startsWith("{")) {
        try {
          const j = JSON.parse(trimmed);
          if (Array.isArray(j)) incoming = j.map(String);
          else if (Array.isArray(j.words)) incoming = j.words.map(String);
        } catch (_) { incoming = trimmed.split(/\r?\n/); }
      } else incoming = trimmed.split(/\r?\n|[，,、;；]/);
      incoming = incoming.map((s) => s.replace(/^[\s\-*•·"'“”‘’「」，,、;；]+|[\s"'“”‘’「」，,、;；]+$/g, "")).filter(Boolean);
      if (!incoming.length) { toast("这个文件里没找到词条（txt 每行一个，json 用数组或 words 字段）", true); return; }
      const before = hotwords.length;
      await persistHotwords(hotwords.concat(incoming));
      if (hotwords.length > before) toast("导入完成，现有 " + hotwords.length + " 个热词");
    } catch (err) { toast("读不了这个文件：" + errText(err), true); }
  });
  pageLoaders.hotwords = loadHotwords;

  // ───────────── 历史 ─────────────
  let histOffset = 0, histTotal = 0, histItems = [], HIST_PAGE = 50, histLoading = false;
  async function loadHistory(reset) {
    if (reset) { histOffset = 0; histItems = []; histTotal = 0; renderHistory(); }
    if (histLoading) return;
    histLoading = true;
    try {
      const r = await safe(() => invoke("list_history", { limit: HIST_PAGE, offset: histOffset }));
      if (!r) return;
      histTotal = r.total; histItems = histItems.concat(r.items || []); histOffset += (r.items || []).length;
      renderHistory();
    } finally { histLoading = false; }
  }
  function histClock(ts) {
    const s = String(ts == null ? "" : ts);
    const m = s.match(/(\d{4})-(\d{2})-(\d{2})[T ]?(\d{2}):(\d{2})/);
    const now = new Date();
    const today = now.getFullYear() + "-" + String(now.getMonth() + 1).padStart(2, "0") + "-" + String(now.getDate()).padStart(2, "0");
    if (m) return m[1] + "-" + m[2] + "-" + m[3] === today ? m[4] + ":" + m[5] : m[2] + "-" + m[3] + " " + m[4] + ":" + m[5];
    const d = new Date(s);
    if (isNaN(d.getTime())) return s;
    const p = (n) => String(n).padStart(2, "0");
    const hm = p(d.getHours()) + ":" + p(d.getMinutes());
    return d.getFullYear() + "-" + p(d.getMonth() + 1) + "-" + p(d.getDate()) === today ? hm : p(d.getMonth() + 1) + "-" + p(d.getDate()) + " " + hm;
  }
  function histPreview(text) {
    const t = String(text == null ? "" : text).replace(/\s+/g, " ").trim();
    const head = Array.from(t).slice(0, 25).join("");
    return Array.from(t).length > 25 ? head + "…" : head;
  }
  function renderHistory() {
    $("hist-total").textContent = "共 " + histTotal + " 条";
    $("hist-list").innerHTML = histItems.map((h) =>
      `<div class="hist-item" data-id="${esc(h.id)}" title="点击复制全文"><div class="hist-text">${esc(histPreview(h.text))}</div><span class="hist-time">${esc(histClock(h.ts))}</span><button class="hist-del" type="button" data-del="${esc(h.id)}" title="删除这条" aria-label="删除这条">×</button></div>`).join("");
    $("hist-empty").classList.toggle("hidden", histItems.length > 0);
    const more = histItems.length < histTotal;
    $("btn-hist-more").classList.toggle("hidden", !more);
    $("btn-hist-more").textContent = "加载更多（还有 " + Math.max(0, histTotal - histItems.length) + " 条）";
  }
  async function copyText(text) {
    try { await navigator.clipboard.writeText(text); return true; } catch (_) {}
    try {
      const ta = document.createElement("textarea");
      ta.value = text; ta.style.position = "fixed"; ta.style.opacity = "0";
      document.body.appendChild(ta); ta.select();
      const ok = document.execCommand("copy"); document.body.removeChild(ta); return ok;
    } catch (_) { return false; }
  }
  $("hist-list").addEventListener("click", async (e) => {
    const del = e.target.closest(".hist-del");
    if (del) {
      e.stopPropagation();
      const did = Number(del.dataset.del);
      const target = histItems.find((x) => Number(x.id) === did);
      if (!target || !confirm(trMsg("删除这条历史？\n「" + histPreview(target.text) + "」"))) return;
      const r = await safe(() => invoke("delete_history", { id: did }));
      if (!r) return;
      histItems = histItems.filter((x) => Number(x.id) !== did);
      histTotal = Math.max(0, histTotal - 1);
      histOffset = Math.max(0, histOffset - 1);
      renderHistory();
      toast("已删除这条历史");
      return;
    }
    const row = e.target.closest(".hist-item"); if (!row) return;
    const id = Number(row.dataset.id);
    const item = histItems.find((x) => Number(x.id) === id); if (!item) return;
    const ok = await copyText(String(item.text || ""));
    toast(ok ? "已复制：" + histPreview(item.text) : "复制失败，请手动选中文字", !ok);
  });
  pageLoaders.history = () => loadHistory(true);
  $("btn-hist-more").onclick = () => loadHistory(false);
  $("btn-hist-export").onclick = async () => {
    const r = await safe(() => invoke("export_history", { path: null }));
    if (r) toast("已导出 " + r.rows + " 条到 " + r.path);
  };
  $("btn-hist-clear").onclick = async () => {
    if (!confirm(trMsg("清空全部历史？清空后找不回来，建议先「导出 CSV」。"))) return;
    const r = await safe(() => invoke("clear_history"));
    if (!r) return;
    toast("已清空 " + r.removed + " 条历史");
    loadHistory(true);
  };

  // ───────────── 使用情况 ─────────────
  // 名著折算照旧版 books.py：超过 90 万字统一用《红楼梦》（程乙本 731,017 字）当单位。
  const UNIT_CHARS = 900000, HONGLOU_CHARS = 731017;
  const BOOKS = [
    { t: "金刚经", a: "鸠摩罗什 译", n: 5176 }, { t: "孙子兵法", a: "孙武", n: 6000 },
    { t: "菜根谭", a: "洪应明", n: 15000 }, { t: "变形记", a: "卡夫卡", n: 22000 },
    { t: "庄子", a: "庄周", n: 25000 }, { t: "老人与海", a: "海明威", n: 27000 },
    { t: "孟子", a: "孟轲", n: 35000 }, { t: "诗经", a: "佚名", n: 40000 },
    { t: "边城", a: "沈从文", n: 65000 }, { t: "彷徨", a: "鲁迅", n: 70000 },
    { t: "世说新语", a: "刘义庆", n: 80000 }, { t: "人间失格", a: "太宰治", n: 90000 },
    { t: "骆驼祥子", a: "老舍", n: 118000 }, { t: "中国小说史略", a: "鲁迅", n: 160000 },
    { t: "1984", a: "奥威尔", n: 200000 }, { t: "百年孤独", a: "马尔克斯", n: 260000 },
    { t: "三国演义", a: "罗贯中", n: 730000 }, { t: "金瓶梅", a: "兰陵笑笑生", n: 752278 },
    { t: "西游记", a: "吴承恩", n: 820000 }, { t: "水浒传", a: "施耐庵", n: 900000 },
  ];
  const FRACTIONS = [[1, 10, "十分之一"], [1, 5, "五分之一"], [1, 4, "四分之一"], [1, 3, "三分之一"], [2, 5, "五分之二"], [1, 2, "二分之一"], [3, 5, "五分之三"], [2, 3, "三分之二"], [3, 4, "四分之三"], [4, 5, "五分之四"], [9, 10, "十分之九"]];
  function wan(n) {
    n = Number(n) || 0;
    if (n >= 100000000) return (n / 100000000).toFixed(1) + "亿字";
    if (n >= 10000) return (n / 10000).toFixed(1) + "万字";
    return String(n);
  }
  function bookPhrase(total) {
    total = Math.max(0, Math.floor(Number(total) || 0));
    if (total === 0) return { title: "—", pct: "", source: "开始听写后这里会变成一本本书" };
    if (total > UNIT_CHARS) {
      return { title: (total / HONGLOU_CHARS).toFixed(1) + " 本《红楼梦》", pct: "", source: "曹雪芹 · " + wan(HONGLOU_CHARS) + " 为 1 本" };
    }
    let book = BOOKS[0];
    for (const b of BOOKS) { if (b.n >= total) { book = b; break; } }
    const ratio = total / book.n;
    let pct;
    if (ratio >= 0.995) pct = "已输入整本";
    else if (ratio >= 0.95) pct = "快读完了";
    else if (ratio < 0.10) pct = "已输入 " + (ratio * 100).toFixed(1) + "%";
    else {
      pct = "已输入 " + Math.round(ratio * 100) + "%";
      for (const [a, b, name] of FRACTIONS) {
        if (Math.abs(ratio - a / b) <= 0.06 * (a / b)) { pct = "已输入 " + name; break; }
      }
    }
    return { title: "《" + book.t + "》", pct, source: book.a + " · " + wan(book.n) };
  }
  async function loadUsage() {
    const u = await safe(() => invoke("get_usage"));
    if (!u) return;
    const total = Number(u.totalChars) || 0;
    $("st-total-chars").textContent = total.toLocaleString();
    $("st-today-chars").textContent = "今日 " + (Number(u.todayChars) || 0).toLocaleString() + " 字";
    $("st-days").textContent = (Number(u.days) || 0) + " 天";
    $("st-first").textContent = u.first ? "从 " + u.first + " 开始" : "还没有记录";
    const bp = bookPhrase(total);
    $("st-book").innerHTML = esc(bp.title) + (bp.pct ? ` <span class="pct">${esc(bp.pct)}</span>` : "");
    $("st-source").textContent = bp.source;
    $("st-count").textContent = (Number(u.totalCount) || 0).toLocaleString();
    const minutes = (Number(u.totalMs) || 0) / 60000;
    if (minutes <= 0) $("st-time").textContent = "0 分钟";
    else if (minutes < 10) $("st-time").textContent = minutes.toFixed(1) + " 分钟";
    else if (minutes < 60) $("st-time").textContent = Math.round(minutes) + " 分钟";
    else $("st-time").textContent = Math.floor(minutes / 60) + " 小时 " + Math.round(minutes % 60) + " 分";
    const cpm = (Number(u.totalMs) || 0) > 12000 ? Math.round(total / minutes) : 0;
    $("st-speed").textContent = cpm ? cpm.toLocaleString() + " 字" : "—";
    renderUsageBars(u.daily);
  }
  function renderUsageBars(daily) {
    const map = {};
    (daily || []).forEach((d) => { map[d.date] = Number(d.chars) || 0; });
    const days = [];
    const now = new Date();
    const pad = (n) => String(n).padStart(2, "0");
    for (let i = 13; i >= 0; i--) {
      const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() - i);
      const key = d.getFullYear() + "-" + pad(d.getMonth() + 1) + "-" + pad(d.getDate());
      days.push({ key, label: pad(d.getMonth() + 1) + "-" + pad(d.getDate()), chars: map[key] || 0 });
    }
    const max = Math.max(1, ...days.map((d) => d.chars));
    const any = days.some((d) => d.chars > 0);
    $("heat-empty").classList.toggle("hidden", any);
    $("heat-bars").innerHTML = days.map((d, i) => {
      const h = d.chars ? Math.max(4, Math.round((d.chars / max) * 100)) : 0;
      const today = i === days.length - 1;
      return `<div class="heat-col${today ? " today" : ""}" title="${esc(d.key)} · ${d.chars.toLocaleString()} 字"><span class="heat-val">${d.chars ? esc(wan(d.chars)) : ""}</span><div class="heat-track"><div class="heat-bar" style="height:${h}%"></div></div><span class="heat-lab">${today ? "今天" : esc(d.label)}</span></div>`;
    }).join("");
  }
  pageLoaders.usage = loadUsage;

  // ───────────── 模型与资源 ─────────────
  let resources = null;
  const downloading = {}; // id -> { done, pct, text }
  const engineDownloading = {}; // 引擎下载：id -> { done, pct, text }
  function fmtBytes(n) {
    if (n == null) return "-";
    if (n >= 1073741824) return (n / 1073741824).toFixed(2) + " GB";
    if (n >= 1048576) return (n / 1048576).toFixed(1) + " MB";
    if (n >= 1024) return (n / 1024).toFixed(0) + " KB";
    return n + " B";
  }
  async function loadResources(hash) {
    let r;
    try {
      r = await invoke("list_resources", { hash: !!hash });
    } catch (e) {
      toast(errText(e), true);
      if (hash) resCheck("扫描校验失败", true, 2000);
      return false;
    }
    if (!r) return false;
    resources = r;
    $("model-dir-hint").textContent = "以下模型二选一即可";
    const stById = {}; (r.items || []).forEach((x) => { stById[x.id] = x; });
    // 显卡扫描只推荐一种引擎：只渲染清单里被推荐的那一项（后端 list_resources 已过滤），CPU 仅在无可用显卡时出现。
    if (r.gpu) $("gpu-hint").textContent = "本机显卡：" + (r.gpu.summary || "未发现可用显卡") + " · 只保留这一种引擎";
    $("engine-list").innerHTML = (r.engines || []).map((e) => {
      const st = stById[e.id] || {};
      const dl = engineDownloading[e.id];
      const busy = dl && !dl.done;
      const badge = busy ? `<span class="badge warn">下载中</span>` : st.ok ? `<span class="badge ok">已就绪</span>` : st.present ? `<span class="badge err">校验未通过</span>` : `<span class="badge warn">未下载</span>`;
      let btn;
      if (busy) btn = `<button class="btn" type="button" disabled>下载中…</button>`;
      else if (st.ok) btn = `<span class="tag">当前可用</span>`;
      else btn = `<button class="btn primary" type="button" data-dl-engine="${esc(e.id)}">下载</button>`;
      const prog = busy ? `<div class="progress"><div id="engprog-${esc(e.id)}" style="width:${dl.pct || 0}%"></div></div><div class="res-sub" id="engprogtext-${esc(e.id)}">${dl.text || "准备中…"}</div>` : "";
      const sizeText = e.archiveBytes ? "下载包 " + fmtBytes(e.archiveBytes) : fmtBytes(e.bytes);
      return `<div class="res-item"><div class="res-icon">⚙</div><div class="res-main"><div class="res-title">${esc(e.label)} ${badge}</div>
        <div class="res-sub">${esc(e.id)} · ${esc(e.backend || "")} · ${sizeText} · 保存到 ${esc(st.path || ((r.engineDir || "") + "/" + e.file))}</div>${prog}</div>${btn}</div>`;
    }).join("") || `<div class="empty">没有推荐的引擎条目</div>`;
    $("model-list").innerHTML = (r.models || []).map((m) => {
      const st = stById[m.id] || {};
      const dl = downloading[m.id];
      const running = dl && !dl.done;
      const active = !!r.activeModel && r.activeModel === m.id && !!st.ok;
      let cls, okBadge;
      if (st.ok && active) { cls = "model-ready model-active"; okBadge = `<span class="badge accent">正在使用</span>`; }
      else if (st.ok) { cls = "model-ready"; okBadge = `<span class="badge ok">待使用</span>`; }
      else if (st.present) { cls = "model-bad"; okBadge = `<span class="badge err">文件不符合清单</span>`; }
      else { cls = "model-missing"; okBadge = `<span class="badge ok">需下载</span>`; }
      let btn = "";
      if (running) btn = `<button class="btn" type="button" disabled>下载中…</button>`;
      else if (!st.ok) btn = `<button class="btn primary" type="button" data-dl="${esc(m.id)}">下载</button>`;
      const prog = running ? `<div class="progress"><div id="prog-${esc(m.id)}" style="width:${dl.pct || 0}%"></div></div><div class="res-sub" id="progtext-${esc(m.id)}">${dl.text || "准备中…"}</div>` : "";
      const attrs = active ? `aria-current="true"` : (st.ok && !running ? `tabindex="0" role="button" aria-label="使用 ${esc(m.label)}"` : "");
      const tip = st.ok && !active ? `<span class="model-tip hint">点这张卡切换使用</span>` : "";
      return `<div class="model-card res-item ${cls}" data-model="${esc(m.id)}" ${attrs}><div class="res-icon">◈</div><div class="res-main"><div class="res-title">${esc(m.label)} ${okBadge}${tip}</div>
        <div class="res-sub">${esc(m.id)} · ${fmtBytes(m.bytes)}</div>
        <div class="res-sub res-path">${esc(st.path || ((r.modelDir || "") + "/" + m.file))}</div>${prog}</div>${btn}</div>`;
    }).join("") || `<div class="empty">模型清单为空</div>`;
    return true;
  }
  pageLoaders.models = () => loadResources(false);
  $("btn-res-refresh").onclick = async () => {
    const b = $("btn-res-refresh");
    if (b.disabled) return;
    b.disabled = true;
    b.textContent = "校验中…";
    resCheck("", false);
    let ok = false;
    try {
      ok = await loadResources(true);
    } finally {
      b.disabled = false;
      b.textContent = "重新校验";
    }
    if (ok) resCheck("已扫描校验成功", false, 2000);
  };
  $("model-list").addEventListener("click", async (e) => {
    const b = e.target.closest("button[data-dl]"); if (!b) return;
    const id = b.dataset.dl;
    downloading[id] = { done: false, pct: 0, text: "启动下载…" };
    loadResources(false);
    const poll = setInterval(async () => {
      try {
        const p = await invoke("model_progress", { id });
        const d = downloading[id]; if (!d || d.done) return;
        const pct = Math.min(100, Math.round((p.downloaded || 0) / Math.max(1, p.bytes) * 100));
        d.pct = pct; d.text = fmtBytes(p.downloaded || 0) + " / " + fmtBytes(p.bytes) + "（" + pct + "%）";
        const bar = document.getElementById("prog-" + id); if (bar) bar.style.width = pct + "%";
        const pt = document.getElementById("progtext-" + id); if (pt) pt.textContent = d.text;
      } catch (_) {}
    }, 900);
    try {
      await invoke("download_model", { id });
      toast("模型已下载并通过校验：" + id);
    } catch (err) {
      toast("下载失败：" + errText(err), true);
    } finally {
      clearInterval(poll);
      if (downloading[id]) downloading[id].done = true;
      loadResources(false);
    }
  });
  // 模型卡：已下载未选中的卡（绿框「待使用」）点一下 → 写入 active_model 并让核心重启用该模型；整卡换成当前风格的选中色。
  async function selectModel(id) {
    if (!id || !resources) return;
    if (resources.activeModel === id) return;
    const m = (resources.models || []).find((x) => x.id === id);
    try {
      await invoke("save_settings", { settings: { active_model: id } });
      settings.active_model = id;
      await loadResources(false);
      toast("已切换为「" + (m ? m.label : id) + "」并正在重启引擎");
    } catch (e) {
      toast("切换模型失败：" + errText(e), true);
    }
  }
  $("model-list").addEventListener("click", (e) => {
    if (e.target.closest("button[data-dl]")) return;
    const card = e.target.closest(".model-card.model-ready");
    if (card) selectModel(card.dataset.model);
  });
  $("model-list").addEventListener("keydown", (e) => {
    if (e.key !== "Enter" && e.key !== " ") return;
    const card = e.target.closest(".model-card.model-ready");
    if (card) { e.preventDefault(); selectModel(card.dataset.model); }
  });
  // 引擎下载：只下载本机显卡推荐的那一种，下载 + 解压校验由后端完成，这里只显示进度。
  $("engine-list").addEventListener("click", async (e) => {
    const b = e.target.closest("button[data-dl-engine]"); if (!b) return;
    const id = b.dataset.dlEngine;
    if (engineDownloading[id] && !engineDownloading[id].done) return;
    engineDownloading[id] = { done: false, pct: 0, text: "正在下载引擎包…" };
    loadResources(false);
    const poll = setInterval(async () => {
      try {
        const p = await invoke("engine_progress", { id });
        const d = engineDownloading[id]; if (!d || d.done) return;
        const pct = Math.min(100, Math.round((p.downloaded || 0) / Math.max(1, p.bytes) * 100));
        d.pct = pct;
        d.text = "下载引擎包 " + fmtBytes(p.downloaded || 0) + " / " + fmtBytes(p.bytes) + "（" + pct + "%）" + (pct >= 100 ? " · 正在解压并校验，请稍候…" : "");
        const bar = document.getElementById("engprog-" + id); if (bar) bar.style.width = pct + "%";
        const pt = document.getElementById("engprogtext-" + id); if (pt) pt.textContent = d.text;
      } catch (_) {}
    }, 900);
    try {
      await invoke("download_engine", { id });
      toast("引擎已下载并通过校验：" + id);
    } catch (err) {
      toast("引擎下载失败：" + errText(err), true);
    } finally {
      clearInterval(poll);
      if (engineDownloading[id]) engineDownloading[id].done = true;
      loadResources(false);
      try { pollState(); } catch (_) {}
    }
  });

  // ───────────── 关于 / 诊断 / 自启动 ─────────────
  async function loadAbout() {
    const a = await safe(() => invoke("get_autostart_status"));
    if (a) {
      $("sw-autostart").checked = !!a.enabled;
      $("auto-detail").textContent = "当前写入：" + (a.ours ? a.ours : "未设置");
      // 旧版开机项界面已移除；后台只写/清本版自己的开机项。
    }
  }
  pageLoaders.general = loadAbout; // 开机自启动卡片已挪到「常规」页底部
  $("sw-autostart").addEventListener("change", async (e) => {
    const r = await safe(() => invoke("set_autostart", { enabled: e.target.checked }), e.target.checked ? "已设置开机自启动" : "已取消开机自启动");
    if (r) { $("sw-autostart").checked = !!r.enabled; $("auto-detail").textContent = "当前写入：" + (r.ours || "未设置"); }
    else { try { const a = await invoke("get_autostart_status"); $("sw-autostart").checked = !!a.enabled; } catch (_) {} }
  });
  $("btn-diag").onclick = async () => {
    $("diag-report").textContent = "诊断中…";
    const r = await safe(() => invoke("diagnose"));
    if (!r) { $("diag-report").textContent = "诊断失败，请看下方轻提示。"; return; }
    const en = isEN();
    const lines = en ? [
      "Data folder      " + r.dataRoot + (r.configExists ? " (config present)" : " (no config yet)"),
      "Engine health    " + (r.engineOk ? "OK" : "Unreachable") + "  " + r.engineHealth,
      "Engine URL       " + r.engineUrl,
      "Resources        " + (r.resourcesOk ? "All passed" : "Missing or mismatched resources"),
      "Hot words        " + r.hotwordCount,
      "Server config    " + (r.serverJsonExists ? r.serverJson || "Generated" : "Not generated yet (written on first engine start)"),
      "History database " + r.historyDb,
      "Logs folder      " + r.logsDir,
    ] : [
      "数据目录        " + r.dataRoot + (r.configExists ? "（配置存在）" : "（尚无配置文件）"),
      "引擎健康        " + (r.engineOk ? "正常" : "不可达") + "  " + r.engineHealth,
      "引擎地址        " + r.engineUrl,
      "资源校验        " + (r.resourcesOk ? "全部通过" : "存在缺失或不符合清单的资源"),
      "热词数量        " + r.hotwordCount,
      "服务端配置      " + (r.serverJsonExists ? r.serverJson || "已生成" : "尚未生成（首次启动引擎时写入）"),
      "历史库          " + r.historyDb,
      "日志目录        " + r.logsDir,
    ];
    (r.resources || []).forEach((x) => lines.push("  · " + x.kind + " " + x.id + "  " + (x.ok ? "OK" : x.present ? (en ? "verification failed" : "校验未通过") : (en ? "missing" : "缺失")) + "  " + fmtBytes(x.expected_bytes)));
    $("diag-report").textContent = lines.join("\n");
  };
  $("btn-health").onclick = async () => {
    const r = await safe(() => invoke("engine_health"));
    if (!r) return;
    if (r.ok) toast("引擎在线：" + r.backend + " v" + r.version + " · 模型数 " + r.models + " · 端口 " + r.port);
    else toast("引擎不可达：" + (r.error || "未知原因"), true);
  };
  $("btn-quit").onclick = async () => {
    if (!confirm(trMsg("退出话痨熊？听写服务会一并停止。"))) return;
    invoke("quit_app");
  };

  // ───────────── 翻译 ─────────────
  function trPatch(patch, msg) {
    return savePatch({ translate: patch }, msg).then((r) => { if (!r) renderSettings(); return r; });
  }
  $("tr-enabled").addEventListener("change", (e) => {
    trPatch({ enabled: e.target.checked }, e.target.checked ? "翻译已开启，按翻译热键即可说话翻译" : "翻译已关闭");
  });
  $("tr-lang").addEventListener("change", (e) => trPatch({ target: e.target.value }, "目标语言已保存：译成" + e.target.value));
  $("tr-endpoint").addEventListener("change", (e) => trPatch({ endpoint: e.target.value.trim() }, "翻译接口地址已保存"));
  $("tr-model").addEventListener("change", (e) => trPatch({ model: e.target.value.trim() }, "模型名已保存"));
  $("btn-tr-test").onclick = async () => {
    const btn = $("btn-tr-test");
    const endpoint = $("tr-endpoint").value.trim();
    const model = $("tr-model").value.trim();
    if (!endpoint) { toast("先填写翻译接口地址", true); $("tr-endpoint").focus(); return; }
    btn.disabled = true; const label = btn.textContent; btn.textContent = "测试中…";
    $("tr-test-result").textContent = "正在请求 " + endpoint + " …";
    try {
      const reply = await invoke("test_translate", { endpoint, model });
      $("tr-test-result").textContent = "连接正常，模型回复：" + reply;
      toast("翻译接口连接正常");
    } catch (e) {
      $("tr-test-result").textContent = "连接失败：" + errText(e);
      toast("连接失败：" + errText(e), true);
    } finally { btn.disabled = false; btn.textContent = label; }
  };

  // ───────────── 启动 ─────────────
  async function boot() {
    const r = await invoke("get_settings");
    settings = r.settings; paths = r.paths || {};
    window.__hlzVersion = r.version || "1.0.1";
    renderSettings();
    // 启动时 Rust 已按 config.json 的 appearance 套好原生材质；这里只取回实际结果，不重复落盘。
    // 配置里还没有 appearance 时取 localStorage 里的上次选择，让它与原生材质对齐。
    const saved = settings.appearance || localStorage.getItem("hlz-material") || "dark";
    await switchMaterial(saved, false);
    if (r.warnings && r.warnings.length) toast("配置有告警：" + r.warnings.join("；"), true);
    gotoPage("general");
    pollState();
    syncMaximized();
  }
  boot().catch((e) => toast("初始化失败：" + errText(e), true));
  // 托盘或其它入口改了配置时同步刷新
  if (T.event && T.event.listen) T.event.listen("hlz://settings-changed", async () => { try { settings = (await invoke("get_settings")).settings; renderSettings(); } catch (_) {} });
})();
