#!/usr/bin/env python3
"""Generate byte/string parity fixtures from the read-only legacy Python.

Only pure functions/constants are extracted with ast and executed; importing
dictate.py itself would touch Win32 and user paths, so it is never imported.
Run from anywhere:
    python scripts/gen_legacy_fixtures.py --legacy <path-to-a-legacy-dictate.py>
"""
from __future__ import annotations

import argparse
import ast
import json
import re
from pathlib import Path
from types import SimpleNamespace

WANT_FUNCS = {"dedup_double", "_dict_norm", "_dict_words", "apply_dict", "_resample_to_16k_mono"}
WANT_NAMES = {"_CJK_DIGIT", "_LATIN_SPAN", "SR"}


def load_legacy(path: Path):
    source = path.read_text(encoding="utf-8")
    tree = ast.parse(source)
    lines = source.splitlines(keepends=True)
    namespace = {"re": re}
    found = set()
    for node in tree.body:
        if isinstance(node, ast.FunctionDef) and node.name in WANT_FUNCS:
            code = "".join(lines[node.lineno - 1 : node.end_lineno])
            exec(compile(code, str(path), "exec"), namespace)
            found.add(node.name)
        elif isinstance(node, ast.Assign):
            names = {t.id for t in node.targets if isinstance(t, ast.Name)} & WANT_NAMES
            if names:
                exec(compile(ast.get_source_segment(source, node), str(path), "exec"), namespace)
    missing = WANT_FUNCS - found
    if missing:
        raise SystemExit(f"legacy source is missing functions: {sorted(missing)}")
    return namespace


def split_words(raw: str) -> list[str]:
    normalized = raw.replace("，", ",").replace("、", ",").replace("\n", ",")
    return [word.strip() for word in normalized.split(",") if word.strip()]


def pcm_hex(values: list[int]) -> str:
    out = bytearray()
    for value in values:
        if not -32768 <= value <= 32767:
            raise ValueError(f"sample out of i16 range: {value}")
        out += int(value).to_bytes(2, "little", signed=True)
    return out.hex()


def main() -> None:
    repo = Path(__file__).resolve().parents[1]
    parser = argparse.ArgumentParser()
    parser.add_argument("--legacy", type=Path, default=repo.parent / "dictate.py", help="旧版 Python 听写源码路径")
    parser.add_argument(
        "--out",
        type=Path,
        default=repo / "crates" / "hlz-text" / "tests" / "fixtures" / "legacy_parity.json",
    )
    args = parser.parse_args()

    ns = load_legacy(args.legacy)
    dedup = ns["dedup_double"]
    apply_dict = ns["apply_dict"]
    resample = ns["_resample_to_16k_mono"]

    dedup_inputs = [
        "",
        "你好",
        "hello,hello",
        "ab,ab",
        "abc,abc",
        "你好,你好",
        "你好，你好",
        "你好，你好。",
        "你好，你好！",
        "你好，你好 ",
        "  hello,hello  ",
        "今天天气不错，今天天气不错",
        "今天天气不错，今天天气不错。",
        "今天天气不错。今天天气不错。",
        "今天天气不错今天天气不错",
        "今天天气不错 今天天气不错",
        "今天天气不错 今天天气不错。",
        "今天天气不错  今天天气不错",
        "abc，def",
        "你好世界你好世界",
        "你好世界你好世界。",
        "你好，你好，",
        "你好，你好、",
        "ha,ha",
        "a,b",
        "，，",
        "今天我们测试语音输入法。今天我们测试语音输入法。",
        "前一半，重复部分，后一半",
        "今天 明天",
    ]
    dedup_cases = [{"input": s, "expected": dedup(s)} for s in dedup_inputs]

    # (text, raw comma-separated hotword config as stored by the legacy UI)
    dict_inputs = [
        ("用 r2-t2 和 AudioCpp 测试", "R2T2，audio cpp"),
        ("这个 audio cpp 好用，AudioCpp 也行", "audio.cpp"),
        ("audio cpp", "AudioCpp"),
        ("r2t2", "R2T2"),
        ("R2T2", "R2T2"),
        ("r2t2abc", "R2T2"),
        ("前粘r2t2后", "R2T2"),
        ("我用r2t2测试", "R2T2"),
        ("hello r2t2", "R2T2"),
        ("xr2t2", "R2T2"),
        ("xr2t2x", "R2T2"),
        ("helloR2T2world", "R2T2"),
        ("_R2T2_", "R2T2"),
        ("r2t2", "R2T2,audio.cpp"),
        ("audio_cpp", "audio.cpp"),
        ("audio.cpp", "audio.cpp"),
        ("audio cpp", "audio.cpp"),
        ("AudioCpp", "audio.cpp"),
        ("audio cpp audio.cpp", "audio.cpp"),
        ("R2-T2", "R2T2"),
        ("a b c", "abc"),
        ("ab", "ab"),
        ("abc", "ab"),
        ("xab", "ab"),
        ("AB", "ab"),
        ("r2t2,r2t2", "R2T2"),
        ("r2t2，r2t2", "R2T2"),
        ("r2t2\nr2t2、R2-T2", "R2T2"),
        ("aud io_cpp", "audio.cpp"),
        ("hello world", "hello world"),
        ("你好，R2T2！", "R2T2"),
        ("audio cpp。下一句", "audio cpp"),
        ("audio．cpp", "audio.cpp"),
        ("ｒ２ｔ２", "R2T2"),
        ("Ｒ２Ｔ２", "R2T2"),
        ("a123", "A一二三"),
        ("123a", "一二三A"),
        ("R一二三", "R一二三"),
        ("r 一二三", "R一二三"),
        ("R2T2", "R2T2,r2-t2"),
        ("R2-T2", "R2T2,r2-t2"),
        ("r2t2", ""),
        ("r2t2", "   "),
        ("", "R2T2"),
        ("中文热词", "中文热词"),
        ("一二三", "一二三"),
        ("a b c", "abc,r2t2"),
        ("用 r2-t2 和 audio cpp", "R2T2，audio cpp，一二三，中文热词"),
    ]
    dict_cases = []
    for text, raw in dict_inputs:
        expected = apply_dict(text, raw)
        dict_cases.append(
            {
                "text": text,
                "hotwords_raw": raw,
                "hotwords": split_words(raw),
                "expected": expected,
            }
        )

    def run_old_resample(channels: int, rate: int, samples: list[int]) -> dict:
        raw = bytes.fromhex(pcm_hex(samples))
        params = SimpleNamespace(sampwidth=2, nchannels=channels, framerate=rate)
        expected = resample(raw, params)
        return {
            "channels": channels,
            "in_rate": rate,
            "out_rate": ns["SR"],
            "input_s16le_hex": raw.hex(),
            "expected_s16le_hex": expected.hex(),
        }

    resample_cases = []
    # 10 ms at 48 kHz, values cover positive, negative and odd/even sample patterns.
    mono_48k = [((i * 37) % 1000 - 500) * 60 for i in range(480)]
    resample_cases.append({"name": "mono_48k_ramp", **run_old_resample(1, 48000, mono_48k)})
    # 10 ms stereo at 44.1 kHz; negative odd sums make floor division observable.
    stereo_44k = []
    for i in range(441):
        left = ((i * 17) % 101) * (1 if i % 2 else -1) - 3
        right = ((i * 29) % 97) * (1 if i % 3 else -1) - 4
        stereo_44k.extend([left, right])
    resample_cases.append({"name": "stereo_44k_floor_mix", **run_old_resample(2, 44100, stereo_44k)})
    # 16 kHz passes through unchanged (except channel mix).
    mono_16k = [32767, -32768, -1, 0, 1, 12345, -12345] * 45 + [7, -7]
    resample_cases.append({"name": "mono_16k_passthrough", **run_old_resample(1, 16000, mono_16k)})
    stereo_16k = []
    for i in range(64):
        stereo_16k.extend([((i * 211) % 65535) - 32768, ((i * 97) % 65535) - 32768])
    resample_cases.append({"name": "stereo_16k_mix", **run_old_resample(2, 16000, stereo_16k)})
    # 48 kHz stereo with a tone: catches interpolation phase and truncation.
    import math

    stereo_48k = []
    for i in range(960):  # 20 ms
        value = int(math.sin(i / 48000 * 2 * math.pi * 440) * 25000)
        stereo_48k.extend([value, value])
    resample_cases.append({"name": "stereo_48k_tone", **run_old_resample(2, 48000, stereo_48k)})
    # Constant and single-frame edge cases.
    resample_cases.append({"name": "constant_44k", **run_old_resample(1, 44100, [-1000] * 441)})
    resample_cases.append({"name": "one_sample_48k", **run_old_resample(1, 48000, [1234])})
    resample_cases.append({"name": "empty_48k", **run_old_resample(1, 48000, [])})

    fixture = {
        "source": "dictate.py",
        "generated_by": "scripts/gen_legacy_fixtures.py",
        "functions": {
            "dedup_double": "dictate.py:959-980",
            "apply_dict": "dictate.py:1057-1105",
            "_resample_to_16k_mono": "dictate.py:684-707",
        },
        "dedup_double": dedup_cases,
        "apply_dict": dict_cases,
        "resample_s16le": resample_cases,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(fixture, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(
        f"wrote {args.out}: dedup={len(dedup_cases)} dict={len(dict_cases)} "
        f"resample={len(resample_cases)}"
    )


if __name__ == "__main__":
    main()
