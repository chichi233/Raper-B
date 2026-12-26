//! 核心/外壳依赖边界检查（回归防踩线）。
//!
//! 两条规则：
//! 1. `crates/` 下的核心 crate 不得通过任何已解析依赖（含传递、dev/build 依赖）
//!    引入 UI/WebView 框架（Tauri、wry、WebView2、egui、iced、GTK 等）；
//! 2. 核心 crate 不得依赖工作区里 `crates/` 之外的非核心包（例如 `apps/hlz-desktop` 外壳）。
//!
//! `analyze` 是纯函数，下面用合成的 metadata 做自测：能抓直接/传递/dev 依赖、
//! 能抓工作区外壳包、不误报系统绑定与音频库、不把外壳自身的 Tauri 依赖算到核心头上。
//!
//! 真实工作区检查走 `cargo metadata --no-deps --offline`（拿工作区成员与路径）
//! 加逐个核心包的 `cargo tree -p <root> --edges all --offline`（拿完整依赖清单）。
//! 不走整库 `cargo metadata`：本机离线缓存里一个与核心无关的 crate 缺失就会让整库解析失败。

use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;
use std::process::Command;

/// 明确点名的 UI/WebView 框架 crate（精确名）。
const FORBIDDEN_EXACT: &[&str] = &[
    "tauri",
    "wry",
    "tao",
    "webview2-com",
    "webview2-com-sys",
    "windows-webview2",
    "webkit2gtk",
    "webkit2gtk-sys",
    "gtk",
    "gtk-sys",
    "gtk4",
    "gdk",
    "gdk4",
    "egui",
    "eframe",
    "egui_extras",
    "egui-wgpu",
    "egui-winit",
    "egui_glow",
    "iced",
    "iced_core",
    "iced_winit",
    "iced_wgpu",
    "iced_glow",
    "iced_widget",
    "dioxus",
    "dioxus-core",
    "dioxus-web",
    "dioxus-desktop",
    "slint",
    "i-slint-core",
    "gpui",
    "floem",
    "leptos",
    "leptos_dom",
    "yew",
    "relm4",
    "freya",
    "winit",
    "glutin",
    "glutin-winit",
    "rfd",
    "native-dialog",
    "muda",
    "tray-icon",
    "sdl2",
    "sdl3",
    "fltk",
    "raylib",
    "qt_core",
    "qt_widgets",
    "cxx-qt",
];

/// 成组发布的 UI/WebView 框架前缀（如 `tauri-build`、`tauri-runtime-wry`、`egui_kittest`）。
const FORBIDDEN_PREFIXES: &[&str] = &[
    "tauri-",
    "tauri_",
    "wry-",
    "wry_",
    "webkit2gtk-",
    "webkit2gtk_",
    "webview2-com-",
    "webview2-com_",
    "egui-",
    "egui_",
    "eframe-",
    "iced-",
    "iced_",
    "dioxus-",
    "dioxus_",
    "slint-",
    "slint_",
    "leptos-",
    "leptos_",
    "relm4-",
    "relm4_",
    "freya-",
    "freya_",
    "gtk4-",
    "gtk4_",
    "gpui-",
    "gpui_",
    "floem-",
    "floem_",
    "winit-",
    "winit_",
    "rfd-",
    "rfd_",
    "muda-",
    "muda_",
    "tray-icon-",
    "tray-icon_",
    "native-dialog-",
    "native-dialog_",
    "qt-",
    "qt_",
];

fn is_forbidden_ui(name: &str) -> bool {
    FORBIDDEN_EXACT.contains(&name) || FORBIDDEN_PREFIXES.iter().any(|p| name.starts_with(p))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Violation {
    root: String,
    chain: Vec<String>,
    reason: String,
}

#[derive(Debug)]
struct Report {
    /// 规则覆盖的核心 crate（workspace 中 manifest 位于 `<workspace_root>/crates/` 的成员）。
    core_roots: Vec<String>,
    /// 按根累计的遍历节点数（同一外部依赖被多个核心 crate 使用时重复计数）。
    checked_nodes: usize,
    /// 实际检查的依赖边数。
    checked_edges: usize,
    violations: Vec<Violation>,
}

fn norm_path(p: &str) -> String {
    p.replace('\\', "/")
}

fn analyze(meta: &Value) -> Result<Report, String> {
    let ws_root = meta["workspace_root"]
        .as_str()
        .ok_or("metadata 缺少 workspace_root")?;
    let ws_norm = norm_path(ws_root.trim_end_matches(['/', '\\']));
    let mut members: BTreeSet<String> = BTreeSet::new();
    for m in meta["workspace_members"]
        .as_array()
        .ok_or("metadata 缺少 workspace_members")?
    {
        members.insert(m.as_str().ok_or("workspace_members 成员不是字符串")?.to_string());
    }
    let mut pkg_name: HashMap<String, String> = HashMap::new();
    let mut pkg_path: HashMap<String, String> = HashMap::new();
    for p in meta["packages"]
        .as_array()
        .ok_or("metadata 缺少 packages")?
    {
        let id = p["id"].as_str().ok_or("package 缺少 id")?;
        let name = p["name"].as_str().ok_or("package 缺少 name")?;
        let path = p["manifest_path"].as_str().unwrap_or("");
        pkg_name.insert(id.to_string(), name.to_string());
        pkg_path.insert(id.to_string(), norm_path(path));
    }
    let crates_prefix = format!("{ws_norm}/crates/");
    let mut core_set: BTreeSet<String> = BTreeSet::new();
    for id in &members {
        let path = pkg_path.get(id).map(String::as_str).unwrap_or("");
        if path.starts_with(&crates_prefix) {
            core_set.insert(pkg_name.get(id).ok_or("工作区成员缺少包名")?.clone());
        }
    }
    if core_set.is_empty() {
        return Err(format!("未发现在 {crates_prefix} 下的核心 crate"));
    }

    // 邻接表：resolve 里出现的每条依赖（normal/build/dev 都算）都进图。
    let mut adj: HashMap<String, Vec<String>> = HashMap::new();
    let nodes = meta["resolve"]["nodes"]
        .as_array()
        .ok_or("metadata 缺少 resolve.nodes")?;
    for n in nodes {
        let id = n["id"].as_str().ok_or("resolve node 缺少 id")?;
        let mut deps = Vec::new();
        if let Some(arr) = n["deps"].as_array() {
            for d in arr {
                if let Some(pkg) = d["pkg"].as_str() {
                    deps.push(pkg.to_string());
                }
            }
        } else if let Some(arr) = n["dependencies"].as_array() {
            for d in arr {
                if let Some(pkg) = d.as_str() {
                    deps.push(pkg.to_string());
                }
            }
        }
        adj.insert(id.to_string(), deps);
    }

    let mut roots: Vec<(String, String)> = Vec::new();
    for id in &members {
        if let Some(name) = pkg_name.get(id) {
            if core_set.contains(name) {
                roots.push((name.clone(), id.clone()));
            }
        }
    }
    roots.sort();

    let mut violations: Vec<Violation> = Vec::new();
    let mut checked_nodes = 0usize;
    let mut checked_edges = 0usize;
    for (root_name, root_id) in &roots {
        if !adj.contains_key(root_id) {
            return Err(format!("resolve 中缺少核心包 {root_name}（{root_id}）"));
        }
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut queue: VecDeque<(String, Vec<String>)> = VecDeque::new();
        seen.insert(root_id.clone());
        queue.push_back((root_id.clone(), vec![root_name.clone()]));
        while let Some((id, chain)) = queue.pop_front() {
            checked_nodes += 1;
            let deps = adj.get(&id).cloned().unwrap_or_default();
            for dep in deps {
                let dep_name = pkg_name
                    .get(&dep)
                    .ok_or_else(|| format!("依赖 {dep} 不在 packages 中（metadata 不完整）"))?
                    .clone();
                checked_edges += 1;
                let mut dep_chain = chain.clone();
                dep_chain.push(dep_name.clone());
                let problem = if is_forbidden_ui(&dep_name) {
                    Some(format!("引入了 UI/WebView 框架依赖 `{dep_name}`"))
                } else if members.contains(&dep) && !core_set.contains(&dep_name) {
                    Some(format!("依赖了工作区非核心（外壳）包 `{dep_name}`"))
                } else {
                    None
                };
                if let Some(reason) = problem {
                    violations.push(Violation {
                        root: root_name.clone(),
                        chain: dep_chain,
                        reason,
                    });
                    continue;
                }
                if seen.insert(dep.clone()) {
                    queue.push_back((dep, dep_chain));
                }
            }
        }
    }
    if checked_edges == 0 {
        return Err("依赖图为空（resolve 没有边），不能当作通过".into());
    }
    Ok(Report {
        core_roots: core_set.into_iter().collect(),
        checked_nodes,
        checked_edges,
        violations,
    })
}

// ---------------------------------------------------------------------------
// 合成 metadata 自测
// ---------------------------------------------------------------------------

struct Synth {
    packages: Vec<Value>,
    nodes: Vec<Value>,
    members: Vec<Value>,
    names: HashMap<String, String>,
}

impl Synth {
    fn new() -> Self {
        Self {
            packages: Vec::new(),
            nodes: Vec::new(),
            members: Vec::new(),
            names: HashMap::new(),
        }
    }

    /// scope: "core"（/repo/crates/...，工作区成员）、"app"（/repo/apps/...，工作区成员）或 "registry"。
    fn add(&mut self, name: &str, scope: &str) -> String {
        let (id, manifest) = match scope {
            "core" => {
                let id = format!("path+file:///repo/crates/{name}#0.1.0");
                self.members.push(json!(id));
                (id, format!("/repo/crates/{name}/Cargo.toml"))
            }
            "app" => {
                let id = format!("path+file:///repo/apps/{name}/src-tauri#0.1.0");
                self.members.push(json!(id));
                (id, format!("/repo/apps/{name}/src-tauri/Cargo.toml"))
            }
            _ => (
                format!("registry+https://github.com/rust-lang/crates.io-index#{name}@1.0.0"),
                format!("/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/{name}-1.0.0/Cargo.toml"),
            ),
        };
        self.packages.push(json!({
            "id": id,
            "name": name,
            "manifest_path": manifest,
        }));
        self.nodes.push(json!({ "id": id, "deps": [] }));
        self.names.insert(id.clone(), name.to_string());
        id
    }

    fn dep(&mut self, from: &str, to: &str, kind: &str) {
        let name = self.names.get(to).cloned().expect("先 add 再 dep");
        let kind_value = if kind == "normal" { Value::Null } else { json!(kind) };
        let node = self
            .nodes
            .iter_mut()
            .find(|n| n["id"].as_str() == Some(from))
            .expect("from 已 add");
        node["deps"].as_array_mut().unwrap().push(json!({
            "name": name,
            "pkg": to,
            "dep_kinds": [{ "kind": kind_value, "target": null }],
        }));
    }

    fn metadata(&self) -> Value {
        json!({
            "packages": self.packages,
            "workspace_members": self.members,
            "workspace_root": "/repo",
            "resolve": { "nodes": self.nodes, "root": null },
        })
    }
}

#[test]
fn self_test_clean_graph_with_core_and_native_deps_passes() {
    let mut s = Synth::new();
    let core = s.add("hlz-core", "core");
    let types = s.add("hlz-types", "core");
    let pill = s.add("hlz-pill", "core");
    let serde = s.add("serde", "registry");
    let windows_sys = s.add("windows-sys", "registry");
    let cpal = s.add("cpal", "registry");
    s.dep(&core, &types, "normal");
    s.dep(&core, &serde, "normal");
    s.dep(&core, &windows_sys, "normal");
    s.dep(&core, &cpal, "normal");
    s.dep(&core, &pill, "normal");
    s.dep(&types, &serde, "normal");
    s.dep(&pill, &windows_sys, "normal");
    let report = analyze(&s.metadata()).expect("干净依赖图应可分析");
    assert_eq!(report.core_roots, ["hlz-core", "hlz-pill", "hlz-types"]);
    assert!(report.violations.is_empty(), "{:#?}", report.violations);
    // 核心 crate 之间可互相依赖；Windows 绑定、音频库等非 UI 依赖放行。
    assert_eq!(report.checked_nodes, 10);
    // 边按「每个父包的一次引用」计数：types、pill 各自再次引用 serde / windows-sys，所以是 9 不是 7。
    assert_eq!(report.checked_edges, 9);
}

#[test]
fn self_test_direct_ui_dependency_is_flagged() {
    let mut s = Synth::new();
    let core = s.add("hlz-core", "core");
    let tauri = s.add("tauri", "registry");
    s.dep(&core, &tauri, "normal");
    let report = analyze(&s.metadata()).unwrap();
    assert_eq!(report.violations.len(), 1, "{:#?}", report.violations);
    let v = &report.violations[0];
    assert_eq!(v.root, "hlz-core");
    assert_eq!(v.chain, ["hlz-core", "tauri"]);
    assert!(v.reason.contains("UI/WebView") && v.reason.contains("tauri"), "{v:?}");

    // 前缀组：tauri-build / eframe 等 build-dependency 也要抓。
    let mut s = Synth::new();
    let core = s.add("hlz-core", "core");
    let tauri_build = s.add("tauri-build", "registry");
    s.dep(&core, &tauri_build, "build");
    let report = analyze(&s.metadata()).unwrap();
    assert_eq!(report.violations.len(), 1, "{:#?}", report.violations);
    assert!(report.violations[0].reason.contains("tauri-build"));
}

#[test]
fn self_test_transitive_ui_dependency_is_flagged() {
    let mut s = Synth::new();
    let core = s.add("hlz-core", "core");
    let helper = s.add("some-helper", "registry");
    let eframe = s.add("eframe", "registry");
    s.dep(&core, &helper, "normal");
    s.dep(&helper, &eframe, "normal");
    let report = analyze(&s.metadata()).unwrap();
    assert_eq!(report.violations.len(), 1, "{:#?}", report.violations);
    let v = &report.violations[0];
    assert_eq!(v.chain, ["hlz-core", "some-helper", "eframe"]);
    assert!(v.reason.contains("eframe"), "{v:?}");
}

#[test]
fn self_test_dev_dependency_ui_is_flagged() {
    let mut s = Synth::new();
    let core = s.add("hlz-core", "core");
    let wry = s.add("wry", "registry");
    s.dep(&core, &wry, "dev");
    let report = analyze(&s.metadata()).unwrap();
    assert_eq!(report.violations.len(), 1, "{:#?}", report.violations);
    assert_eq!(report.violations[0].chain, ["hlz-core", "wry"]);
}

#[test]
fn self_test_workspace_shell_dependency_is_flagged() {
    let mut s = Synth::new();
    let core = s.add("hlz-core", "core");
    let desktop = s.add("hlz-desktop", "app");
    s.dep(&core, &desktop, "normal");
    let report = analyze(&s.metadata()).unwrap();
    assert_eq!(report.violations.len(), 1, "{:#?}", report.violations);
    let v = &report.violations[0];
    assert_eq!(v.chain, ["hlz-core", "hlz-desktop"]);
    assert!(v.reason.contains("非核心") && v.reason.contains("hlz-desktop"), "{v:?}");
}

#[test]
fn self_test_shell_using_tauri_is_not_a_core_violation() {
    let mut s = Synth::new();
    let core = s.add("hlz-core", "core");
    let serde = s.add("serde", "registry");
    let desktop = s.add("hlz-desktop", "app");
    let tauri = s.add("tauri", "registry");
    s.dep(&core, &serde, "normal");
    s.dep(&desktop, &tauri, "normal");
    let report = analyze(&s.metadata()).unwrap();
    assert_eq!(report.core_roots, ["hlz-core"]);
    assert!(report.violations.is_empty(), "{:#?}", report.violations);
}

#[test]
fn self_test_malformed_or_incomplete_metadata_is_an_error_not_a_pass() {
    // 缺 resolve → 报错。
    assert!(analyze(&json!({
        "workspace_root": "/repo",
        "workspace_members": ["x"],
        "packages": [{ "id": "x", "name": "hlz-core", "manifest_path": "/repo/crates/hlz-core/Cargo.toml" }]
    }))
    .is_err());
    // resolve 里缺少核心包自己（节点列表为空）→ 报错，不当作零违例。
    assert!(analyze(&json!({
        "workspace_root": "/repo",
        "workspace_members": ["x"],
        "packages": [{ "id": "x", "name": "hlz-core", "manifest_path": "/repo/crates/hlz-core/Cargo.toml" }],
        "resolve": { "nodes": [] }
    }))
    .is_err());
    // 一个核心 crate 都没有 → 报错，避免路径规则失效后静默通过。
    assert!(analyze(&json!({
        "workspace_root": "/repo",
        "workspace_members": [],
        "packages": [],
        "resolve": { "nodes": [] }
    }))
    .is_err());
}

// ---------------------------------------------------------------------------
// 真实工作区（cargo tree 清单解析）
// ---------------------------------------------------------------------------

/// 解析 `cargo tree --prefix none --format "{p}"` 输出里的包名。
/// 只认 `name vX.Y.Z ...` 形式的行，跳过功能行（`name feature "..."`）。
fn tree_packages(output: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        let mut it = line.split_whitespace();
        let (Some(name), Some(version)) = (it.next(), it.next()) else {
            continue;
        };
        if name.starts_with('[') || !version.starts_with('v') || !version.contains('.') {
            continue;
        }
        if !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    }
    names
}

#[test]
fn self_test_tree_output_parser_ignores_feature_lines_and_dedupes() {
    let sample = "\
hlz-platform v0.1.0 (C:\\repo\\src\\crates\\hlz-platform)\n\
[build-dependencies]\n\
cpal feature \"default\"\n\
cpal v0.15.3\n\
dasp_sample v0.11.0\n\
dasp_sample v0.11.0 (*)\n\
serde v1.0.230 (proc-macro)\n";
    assert_eq!(
        tree_packages(sample),
        ["hlz-platform", "cpal", "dasp_sample", "serde"]
    );
}

fn run_cargo(cargo: &std::ffi::OsStr, args: &[&str], dir: &std::path::Path) -> String {
    let output = Command::new(cargo)
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("启动 cargo 失败（{cargo:?} {args:?}）: {e}"));
    assert!(
        output.status.success(),
        "cargo {args:?} 失败（status={}）:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("cargo 输出不是 UTF-8")
}

#[test]
fn real_workspace_core_crates_have_no_ui_webview_dependency() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("hlz-core 应位于 <workspace>/crates/hlz-core");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let meta_text = run_cargo(
        &cargo,
        &["metadata", "--format-version", "1", "--no-deps", "--offline"],
        workspace,
    );
    let meta: Value = serde_json::from_str(&meta_text).expect("cargo metadata 输出不是 JSON");
    let ws_root = norm_path(
        meta["workspace_root"]
            .as_str()
            .expect("metadata 缺少 workspace_root")
            .trim_end_matches(['/', '\\']),
    );
    let crates_prefix = format!("{ws_root}/crates/");
    // 工作区成员按属主区分核心（crates/ 下）与外壳（其它位置，如 apps/）。
    let mut core_roots: Vec<String> = Vec::new();
    let mut shell_members: Vec<(String, String)> = Vec::new();
    for p in meta["packages"].as_array().expect("metadata 缺少 packages") {
        let path = norm_path(p["manifest_path"].as_str().unwrap_or(""));
        let name = p["name"].as_str().expect("package 缺少 name").to_string();
        if path.starts_with(&crates_prefix) {
            core_roots.push(name);
        } else if path.starts_with(&ws_root) {
            shell_members.push((name, path));
        }
    }
    core_roots.sort();
    let expected = [
        "hlz-core",
        "hlz-engine",
        "hlz-pill",
        "hlz-platform",
        "hlz-storage",
        "hlz-text",
        "hlz-types",
    ];
    for name in expected {
        assert!(
            core_roots.iter().any(|r| r == name),
            "核心 crate 名单缺少 {name}（实际 {core_roots:?}）"
        );
    }

    let mut violations: Vec<String> = Vec::new();
    let mut total_packages = 0usize;
    for root in &core_roots {
        // --edges all 包含普通、构建与 dev 依赖；--prefix none 去掉树线，--format {p} 每行一个包/功能。
        let tree = run_cargo(
            &cargo,
            &[
                "tree",
                "-p",
                root,
                "--edges",
                "all",
                "--offline",
                "--prefix",
                "none",
                "--format",
                "{p}",
            ],
            workspace,
        );
        let names = tree_packages(&tree);
        assert!(
            names.iter().any(|n| n == root),
            "cargo tree 输出未包含根包 {root}，无法当作已检查"
        );
        total_packages += names.len();
        for name in &names {
            if is_forbidden_ui(name) {
                violations.push(format!("{root} → {name}：UI/WebView 框架依赖"));
            }
            if shell_members.iter().any(|(shell, _)| shell == name) && name != root {
                violations.push(format!("{root} → {name}：依赖了工作区外壳包"));
            }
        }
    }
    assert!(
        total_packages > core_roots.len(),
        "依赖包总数过少（{total_packages}），不像完整依赖图"
    );
    assert!(
        violations.is_empty(),
        "核心依赖边界违例（{} 条）:\n{}",
        violations.len(),
        violations.join("\n")
    );
    eprintln!(
        "core boundary OK: roots={:?} packages(per-root sum)={} shell_members={:?}",
        core_roots,
        total_packages,
        shell_members.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>()
    );
}
