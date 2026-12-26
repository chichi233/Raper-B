#!/usr/bin/env python3
"""话痨熊便携版打包器（仅用 Python 标准库）。

不安装、不改注册表。给定六个官方二进制包、编译好的主程序和两份已校验的模型，
生成一个带 userdata 的免安装目录，再压成 ZIP；ZIP 内的顶层目录就是解压后的目录名。
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import stat
import sys
import time
import zipfile
from pathlib import Path, PurePosixPath

APP_NAME = "话痨熊"
VERSION = "1.0.1"
ZIP_ROLL = "话痨熊-Portable-v1.0.1-win-x64"
# 仓库根目录（本文件位于 <仓库根>/pack/ 下）
REPO = Path(__file__).resolve().parents[1]
ROOT = REPO


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while chunk := f.read(8 * 1024 * 1024):
            h.update(chunk)
    return h.hexdigest()


def size_and_hash(path: Path, expected_size: int, expected_sha: str) -> None:
    actual = path.stat().st_size
    if actual != expected_size:
        raise SystemExit(f"体积不符 {path}: 实际 {actual}, 期望 {expected_size}")
    digest = sha256_file(path)
    if digest.lower() != expected_sha.lower():
        raise SystemExit(f"SHA-256 不符 {path}: {digest}")
    print(f"OK {path.name}: {actual} bytes sha256={digest}", flush=True)


def safe_extract(archive: Path, target: Path, expected_names: list[str]) -> None:
    """校验路径/符号链接后解压，若已有同名文件必须字节相同。"""
    with zipfile.ZipFile(archive) as z:
        entries = z.namelist()
        file_entries = [n for n in entries if not n.endswith(("/", "\\"))]
        if len(file_entries) != len(expected_names):
            raise SystemExit(f"{archive.name} 文件条目数变了: {len(file_entries)} != {len(expected_names)}")
        for info in z.infolist():
            name = info.filename.replace("\\", "/")
            pp = PurePosixPath(name)
            if info.is_dir():
                continue
            if pp.is_absolute() or ".." in pp.parts or ":" in name:
                raise SystemExit(f"不安全的 ZIP 路径: {name}")
            if stat.S_ISLNK(info.external_attr >> 16):
                raise SystemExit(f"不打包符号链接: {name}")
            dest = target.joinpath(*pp.parts)
            if not dest.resolve().is_relative_to(target.resolve()):
                raise SystemExit(f"ZIP 路径越界: {name}")
            dest.parent.mkdir(parents=True, exist_ok=True)
            if dest.exists():
                # 主包和 CUDA 运行库若有重名，只接受同字节。
                src_hash = hashlib.sha256(z.read(info)).hexdigest()
                if sha256_file(dest) != src_hash:
                    raise SystemExit(f"CUDA 运行库与主包同名但内容不同: {dest}")
                continue
            with z.open(info) as r, dest.open("wb") as w:
                shutil.copyfileobj(r, w, length=8 * 1024 * 1024)
            # 文件默认权限够用；至少保留可执行权限可读。
            os.chmod(dest, stat.S_IREAD | stat.S_IWRITE)
    print(f"extract {archive.name} → {target} ({len(expected_names)} entries)", flush=True)


def ensure_clean_target(path: Path) -> None:
    if path.exists():
        if not path.is_dir() or not (path / ".package-in-progress").exists():
            raise SystemExit(f"目标已存在且不是未完成的打包目录，拒绝覆盖: {path}")
        print(f"清理未完成的打包目录: {path}", flush=True)
        shutil.rmtree(path)
    path.mkdir(parents=True)


def write_text(path: Path, text: str, *, bom: bool = False) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes((b"\xef\xbb\xbf" if bom else b"") + text.replace("\n", "\r\n").encode("utf-8"))


def portable_config() -> dict:
    # 这些就是随包发布的便携版设置。源码里的 Settings::default().hotkey 以及已安装版均保持原样；
    # 仅此 userdata/config.json 将便携版的操作键设为右 Ctrl（单键，按一下开始、再按一下停止）。
    return {
        "hotkey": "rctrl",
        "trigger_mode": "click",
        "hotkey_mode": "toggle",
        "language": "Chinese",
        "mode": "offline",
        "model": "r2t2-asr",
        "stream_model": "r2t2-asr-stream",
        "inject": "type",
        "overlay": True,
        "overlay_margin": 96,
        "realtime_preview": False,
        "sound_enabled": False,
        "sound": {"start": "", "finish": ""},
        "mute": {"enabled": True, "mode": "system"},
        "agc": True,
        "history_keep": "permanent",
        "translate": {"enabled": False, "hotkey": "rshift", "target": "英语", "endpoint": "http://127.0.0.1:1234/v1/chat/completions", "model": ""},
        "pill_style": "glass-dark",
        "autostart": False,
        "ui_language": "zh",
        "active_model": "r2t2-q4_k_m",
        "appearance": "glass",
    }


def make_readme(manifest: dict) -> str:
    eng_names = "、".join(e["label"] for e in manifest["engines"])
    return f"""话痨熊便携版 v{VERSION}（win-x64）
====================================

怎么用
------
1. 将整个文件夹解压到可写的位置（例如 D:\\RaperB\\话痨熊-Portable-v1.0.1-win-x64）。不要只拖出 exe，也不要在压缩包里直接双击运行。
2. 双击「话痨熊.exe」。首次启动引擎需要几秒；右下角托盘有图标。不需要安装，不需要联网下载模型或引擎。
3. 便携版随包设置的听写键是「右 Ctrl」：在听写开关打开时，按一下开始录音，再按一下结束并转写；也可在「常规」里点击快捷键重新录制。左 Ctrl、左/右 Shift、左/右 Alt 也可以作为单键；设置其他单键或组合键只改本便携版的 userdata\\config.json。源码/product 默认仍是 Ctrl + Shift + F9，没有改你原有安装版的快捷键或设置。
4. 「模型与引擎」显示本机唯一推荐的引擎和识别模型；「常规 › 开机自启动」在便携版请保持关闭，否则系统会记住不稳定的临时路径。

随包内容（离线即可首次听写）
----------------------------
{eng_names}
识别模型：Lite 版 Q4（r2t2-q4_k_m）与标准版 Q8（r2t2-q8_0），两个都在包内，出厂默认用 Lite 版 Q4；在「模型与引擎」可切换为 Q8。首次听写或切换模型都不用联网。

自包含范围与边界
----------------
- 程序、全部四种推理引擎构建与两款识别模型（Lite 版 Q4、标准版 Q8）均在包内；启动时只校验并运行本机显卡推荐的一个引擎（NVIDIA 独占推荐 CUDA、Intel/AMD 推荐 Vulkan、无可用显卡才 CPU），不会把多个引擎同时加载，也不会读取旧安装目录的模型/引擎作为启动所需资源。
- 所有用户数据（配置、历史、热词、下载、日志）默认写入解压目录的 userdata；不写旧版 %LOCALAPPDATA%\\Raper-B-Typer，不改注册表、不要求管理员权限。
- 界面由系统的 Microsoft Edge WebView2 Runtime 渲染。Windows 10 较新版本和 Windows 11 通常已自带；若机器没有它，程序打不开，这是唯一仍需的系统运行库（本包不内置约 1GB 的运行时，也不负责为系统补装）。目标系统为 Windows 10/11 x64。
- 不要把 userdata\\config.json 当通用配置分发：其中是本便携版的右 Ctrl 设定。保留它可直接用；删掉后程序回退源码默认按键 Ctrl+Shift+F9。

校验与还原
----------
SHA256SUMS.txt 列出包内关键大件及成品的校验值；校验命令（PowerShell）：
  Get-FileHash .\\话痨熊.exe -Algorithm SHA256
  Get-FileHash .\\userdata\\models\\r2t2-q4_k_m\\r2t2-q4_k_m.gguf -Algorithm SHA256
  Get-FileHash .\\userdata\\models\\r2t2-q8_0\\r2t2-q8_0.gguf -Algorithm SHA256
想恢复便携版默认右 Ctrl：关闭程序，把 userdata\\config.json 的 "hotkey" 改回 "rctrl"（或删掉配置让程序回退 Ctrl+Shift+F9）。

第三方来源
----------
推理引擎：audio.cpp v0.9.4（0xShug0/audio.cpp），各引擎目录内保留原 LICENSE 和文件。
模型：Confucius4-R2T2（Lite 版 Q4 与标准版 Q8）。详见 第三方组件与来源.txt。
"""


def make_notices(manifest: dict) -> str:
    lines = ["话痨熊便携版 v1.0.1 — 第三方组件与来源", "=" * 46, "第三方组件按各自仓库/发行页的许可证随包分发；各后端子目录保留上游 LICENSE、工具和模型规格文件。", "", "audio.cpp v0.9.4 — https://github.com/0xShug0/audio.cpp/releases/tag/v0.9.4", "- Windows x64 CPU、Vulkan、CUDA 12.4、CUDA 13.3 二进制及 CUDA 运行库均为上游 release asset。", "- 包内文件名、目录映射与完整性依据：src/resources/manifest.json。", ""]
    for e in manifest["engines"]:
        lines += [f"[{e['id']}] {e['label']}", f"  入口: {e['file']} ({e['bytes']} bytes)", f"  前端压缩包: {e['url']}", f"    SHA-256: {e['archive_sha256']}", f"  服务端程序 SHA-256: {e['sha256']}"]
        if e.get("cudart_url"):
            lines += [f"  CUDA 运行库: {e['cudart_url']}", f"    SHA-256: {e['cudart_sha256']}"]
    lines += ["", "[models]", "随包附带两款识别模型（Lite 版 Q4、标准版 Q8）。模型来源与许可信息随上游发行卡："]
    for m in manifest["models"]:
        lines += [f"  {m['label']} / {m['id']}: {m['url']}", f"    {m['bytes']} bytes, SHA-256 {m['sha256']}"]
    lines += ["", "Microsoft Edge WebView2 Runtime：使用目标机器上的系统运行时，本包不分发微软运行时文件。", "Toast/图形界面：Tauri、WebView2 等 Rust/前端依赖的许可随二进制发行按各自项目条款执行；源码依赖见 Cargo.lock。", ""]
    return "\n".join(lines)


def write_zip(stage: Path, output: Path) -> None:
    output.parent.mkdir(parents=True, exist_ok=True)
    if output.exists():
        raise SystemExit(f"输出 ZIP 已存在，拒绝覆盖: {output}")
    files = sorted(p for p in stage.rglob("*") if p.is_file())
    # 可复现：固定文件时间、统一所有者与权限；不依赖源文件的 mtime。
    fixed_time = (2026, 12, 26, 0, 0, 0)
    with zipfile.ZipFile(output, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6, allowZip64=True) as z:
        for p in files:
            rel = p.relative_to(stage.parent).as_posix()
            zi = zipfile.ZipInfo(rel, fixed_time)
            zi.create_system = 3
            zi.external_attr = (0o100644 & 0xFFFF) << 16
            zi.compress_type = zipfile.ZIP_DEFLATED
            with p.open("rb") as src, z.open(zi, "w", force_zip64=p.stat().st_size > 0x7FFFFFFF) as dst:
                while chunk := src.read(8 * 1024 * 1024):
                    dst.write(chunk)
    print(f"zip written: {output} {output.stat().st_size} bytes", flush=True)


def verify_zip(path: Path, top: str) -> dict:
    count = 0
    total = 0
    names: set[str] = set()
    with zipfile.ZipFile(path) as z:
        bad = z.testzip()
        if bad is not None:
            raise SystemExit(f"ZIP CRC 失败: {bad}")
        for info in z.infolist():
            if info.is_dir():
                continue
            n = info.filename
            if not n.startswith(top + "/") or ".." in PurePosixPath(n).parts:
                raise SystemExit(f"ZIP 路径意外: {n}")
            names.add(n)
            count += 1
            total += info.file_size
        for required in ["话痨熊.exe", "portable.flag", "userdata/config.json", "userdata/backends/bin-vulkan/audiocpp_server.exe", "userdata/backends/bin/audiocpp_server.exe", "userdata/backends/bin-cuda12.4/audiocpp_server.exe", "userdata/backends/bin-cuda13.3/audiocpp_server.exe", "userdata/models/r2t2-q4_k_m/r2t2-q4_k_m.gguf", "userdata/models/r2t2-q8_0/r2t2-q8_0.gguf"]:
            if f"{top}/{required}" not in names:
                raise SystemExit(f"ZIP 缺关键文件: {required}")
        for forbidden in [".bak", "logs/", "history.db", "server.json", "config.json.bak"]:
            hits = [n for n in names if forbidden in n and not n.endswith("版权说明")]
            # README 中提到的日志/文件只是文字，不在此处检查内容。
            if hits:
                raise SystemExit(f"ZIP 疑似混入用户运行数据 {forbidden}: {hits[:3]}")
    return {"files": count, "uncompressed_bytes": total}


def main() -> int:
    ap = argparse.ArgumentParser(description="话痨熊便携版打包器")
    ap.add_argument("--raw", type=Path, default=REPO / "data" / "portable" / "raw", help="存放上游引擎/模型原始压缩包的目录")
    ap.add_argument("--stage", type=Path, default=REPO / "out" / "portable" / ZIP_ROLL, help="便携版解压目录")
    ap.add_argument("--output", type=Path, default=REPO / "out" / "portable" / (ZIP_ROLL + ".zip"), help="最终 ZIP 路径")
    ap.add_argument("--app", type=Path, default=REPO / "tmp" / "target" / "x86_64-pc-windows-msvc" / "release" / "hlz-desktop.exe", help="已编译的主程序 exe")
    ap.add_argument("--manifest", type=Path, default=REPO / "resources" / "manifest.json")
    ap.add_argument("--models", type=Path, default=REPO / "data" / "portable" / "models", help="存放两份 GGUF 模型的目录")
    ap.add_argument("--stage-only", action="store_true")
    ap.add_argument("--zip-only", action="store_true", help="只打包已 staging 核对过的目录；不改写 stage")
    args = ap.parse_args()
    started = time.time()
    manifest = json.loads(args.manifest.read_text(encoding="utf-8"))
    if len(manifest["engines"]) != 4 or not any(m["id"] == "r2t2-q4_k_m" for m in manifest["models"]):
        raise SystemExit("资源清单与当前便携版打包器不匹配")
    if not any(m["id"] == "r2t2-q4_k_m" for m in manifest["models"]):
        raise SystemExit("资源清单缺 Lite 版 Q4 模型条目")
    if args.zip_only:
        if args.output.exists():
            raise SystemExit(f"输出已存在: {args.output}")
        what = {p.relative_to(args.stage).as_posix() for p in args.stage.rglob("*") if p.is_file()}
        if len(what) != 1126 or "SHA256SUMS.txt" not in what:
            raise SystemExit(f"stage 文件集数量异常（应为1126）: {len(what)}")
        checks = {}
        for line in (args.stage / "SHA256SUMS.txt").read_text(encoding="utf-8-sig").splitlines():
            digest, rel = line.split(None, 1)
            checks[rel.replace("\\", "/")] = digest
        expected_checks = {f"{args.stage.name}/话痨熊.exe", f"{args.stage.name}/userdata/models/{manifest['models'][0]['file']}", f"{args.stage.name}/userdata/models/{manifest['models'][1]['file']}", *(f"{args.stage.name}/userdata/backends/{e['file']}" for e in manifest["engines"])}
        if set(checks) != expected_checks or len(checks) != 7:
            raise SystemExit("SHA256SUMS.txt 的文件列表与预期关键文件不符")
        for rel, digest in checks.items():
            own = args.stage / rel.removeprefix(args.stage.name + "/")
            if own.resolve().is_relative_to(args.stage.resolve()) is False or sha256_file(own).upper() != digest.upper():
                raise SystemExit(f"校验清单所列文件与实物不符: {rel}")
        if json.loads((args.stage / "userdata" / "config.json").read_text(encoding="utf-8-sig")) != portable_config():
            raise SystemExit("stage 设置不是出厂便携版，拒绝打包运行态目录")
        if sha256_file(args.stage / "话痨熊.exe") != sha256_file(args.app):
            raise SystemExit("stage 主程序不是当前编译产物，请重新 stage")
        for e in manifest["engines"]:
            size_and_hash(args.stage / "userdata" / "backends" / e["file"], e["bytes"], e["sha256"])
        for m in manifest["models"]:
            size_and_hash(args.stage / "userdata" / "models" / m["file"], m["bytes"], m["sha256"])
        write_zip(args.stage, args.output)
        zinfo = verify_zip(args.output, args.stage.name)
        info = {"stage": str(args.stage), "files": len(what), "bytes": sum(p.stat().st_size for p in args.stage.rglob("*") if p.is_file()), "app_sha256": sha256_file(args.app), "models_sha256": {m["id"]: m["sha256"] for m in manifest["models"]}, "raw_sha_checked": True, "zip": str(args.output), "zip_bytes": args.output.stat().st_size, "zip_sha256": sha256_file(args.output), **zinfo}
        write_text(args.output.with_suffix(args.output.suffix + ".sha256"), f"{info['zip_sha256'].upper()}  {args.output.name}\n", bom=True)
        report = args.output.parent / "portable-result.json"
        report.parent.mkdir(parents=True, exist_ok=True)
        report.write_text(json.dumps(info, ensure_ascii=False, indent=2), encoding="utf-8")
        print(json.dumps(info, ensure_ascii=False, indent=2), flush=True)
        return 0
    if args.output.exists() and not args.stage_only:
        raise SystemExit(f"输出已存在: {args.output}")
    ensure_clean_target(args.stage)
    (args.stage / ".package-in-progress").write_text("temporary build marker\n", encoding="utf-8")

    # 1) 主程序：先校验版本与不是带调试端口的测试构建。
    if not args.app.is_file():
        raise SystemExit(f"找不到编译产物: {args.app}")
    app_data = args.app.read_bytes()
    if b"remote-debugging-port" in app_data:
        raise SystemExit("主程序含调试端口标记，拒绝当正式包")
    app_sha = hashlib.sha256(app_data).hexdigest()
    (args.stage / "话痨熊.exe").write_bytes(app_data)
    print(f"app copied: {len(app_data)} bytes sha256={app_sha}", flush=True)

    # 2) 发行标记和便携默认设置。
    (args.stage / "portable.flag").write_bytes(b"")
    config = args.stage / "userdata" / "config.json"
    write_text(config, json.dumps(portable_config(), ensure_ascii=False, indent=2))
    write_text(args.stage / "使用说明.txt", make_readme(manifest), bom=True)
    write_text(args.stage / "第三方组件与来源.txt", make_notices(manifest), bom=True)

    # 3) 引擎：每个发行条目一个目录，CUDA 的运行时 DLL 并入同一个后端目录。
    backends = args.stage / "userdata" / "backends"
    expected_files = {"话痨熊.exe", "portable.flag", "使用说明.txt", "第三方组件与来源.txt", "userdata/config.json"}
    for e in manifest["engines"]:
        key = e["file"].split("/", 1)[0]
        if key not in ("bin-vulkan", "bin", "bin-cuda12.4", "bin-cuda13.3"):
            raise SystemExit(f"不认识的后端目录: {key}")
        target = backends / key
        main_zip = args.raw / PurePosixPath(e["url"]).name
        print(f"verify archive {main_zip.name}", flush=True)
        size_and_hash(main_zip, e["archive_bytes"], e["archive_sha256"])
        with zipfile.ZipFile(main_zip) as z:
            main_names = [i.filename for i in z.infolist() if not i.is_dir()]
            if e["file"].split("/", 1)[1].replace("\\", "/") not in [n.replace("\\", "/") for n in main_names]:
                raise SystemExit(f"{main_zip.name} 缺主程序 {e['file']}")
        safe_extract(main_zip, target, main_names)
        for n in main_names:
            expected_files.add((Path("userdata/backends") / key / PurePosixPath(n.replace("\\", "/"))).as_posix())
        if e.get("cudart_url"):
            cu_zip = args.raw / PurePosixPath(e["cudart_url"]).name
            print(f"verify archive {cu_zip.name}", flush=True)
            size_and_hash(cu_zip, e["cudart_bytes"], e["cudart_sha256"])
            with zipfile.ZipFile(cu_zip) as z:
                cu_names = [i.filename for i in z.infolist() if not i.is_dir()]
            safe_extract(cu_zip, target, cu_names)
            for n in cu_names:
                expected_files.add((Path("userdata/backends") / key / PurePosixPath(n.replace("\\", "/"))).as_posix())
        server = args.stage / "userdata/backends" / e["file"]
        size_and_hash(server, e["bytes"], e["sha256"])

    # 4) 附齐清单中的两款模型（Lite 版 Q4、标准版 Q8）；逐字节校验后复制。
    models_sha = {}
    for model in manifest["models"]:
        if model["id"] not in ("r2t2-q4_k_m", "r2t2-q8_0"):
            raise SystemExit(f"资源清单新增了未纳入打包范围的模型: {model['id']}")
        model_src = args.models / model["file"]
        model_dest = args.stage / "userdata" / "models" / model["file"]
        model_dest.parent.mkdir(parents=True, exist_ok=True)
        print(f"verify model source {model_src}", flush=True)
        size_and_hash(model_src, model["bytes"], model["sha256"])
        shutil.copyfile(model_src, model_dest)
        size_and_hash(model_dest, model["bytes"], model["sha256"])
        expected_files.add("userdata/models/" + model["file"])
        models_sha[model["id"]] = model["sha256"]

    actual_files = {p.relative_to(args.stage).as_posix() for p in args.stage.rglob("*") if p.is_file()}
    actual_files.discard(".package-in-progress")
    if actual_files != expected_files:
        raise SystemExit(f"落盘文件集意外: extra={sorted(actual_files-expected_files)[:12]} missing={sorted(expected_files-actual_files)[:12]}")

    checksum_lines = [f"{app_sha.upper()}  {ZIP_ROLL}/话痨熊.exe"]
    for model in manifest["models"]:
        checksum_lines.append(f"{model['sha256'].upper()}  {ZIP_ROLL}/userdata/models/{model['file']}")
    for e in manifest["engines"]:
        checksum_lines.append(f"{e['sha256'].upper()}  {ZIP_ROLL}/userdata/backends/{e['file']}")
    write_text(args.stage / "SHA256SUMS.txt", "\n".join(checksum_lines) + "\n", bom=True)
    expected_files.add("SHA256SUMS.txt")
    (args.stage / ".package-in-progress").unlink()
    info = {"stage": str(args.stage), "files": len(expected_files), "bytes": sum(p.stat().st_size for p in args.stage.rglob("*") if p.is_file()), "app_sha256": app_sha, "models_sha256": models_sha, "manifest": str(args.manifest), "raw_sha_checked": True}
    if not args.stage_only:
        write_zip(args.stage, args.output)
        zinfo = verify_zip(args.output, args.stage.name)
        info.update({"zip": str(args.output), "zip_bytes": args.output.stat().st_size, "zip_sha256": sha256_file(args.output), **zinfo})
        write_text(args.output.with_suffix(args.output.suffix + ".sha256"), f"{info['zip_sha256'].upper()}  {args.output.name}\n", bom=True)
    info["elapsed_seconds"] = round(time.time() - started, 1)
    report = args.output.parent / "portable-build-result.json"
    report.parent.mkdir(parents=True, exist_ok=True)
    report.write_text(json.dumps(info, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps(info, ensure_ascii=False, indent=2), flush=True)
    return 0


if __name__ == "__main__":
    try:
        sys.stdout.reconfigure(encoding="utf-8", errors="backslashreplace")
    except Exception:
        pass
    raise SystemExit(main())
