#!/usr/bin/env python3
"""把 desktop + ewfuse 合并进根 workspace（第 2 步）。

前置：先运行 `expand_workspace_deps.py --apply`（已把 desktop 各 crate 的 workspace 依赖展开）。

本脚本做：
1. 根 `Cargo.toml`：
   - `members` 追加 219 个 desktop crate + 4 个 tooling crate + `crates/ewfuse`；
   - 删除 `exclude`；
   - `[workspace.package]` 补 `publish = false`（desktop 208 个 crate 继承）；
   - lints：去掉 `unsafe_code = deny`，并入 desktop 的 rust/clippy 集合；
   - `[patch.crates-io]` 并入 desktop 的 13 条；
   - profiles：dev/dbg 用 ewfuse 调优（控制体积）；
   - `[workspace.metadata.dylint]` 指向 `crates/desktop/tooling/lints`。
2. 删除子 workspace 清单/锁/工具链/config。
3. `crates/ewfuse/Cargo.toml`：删除 `[workspace]`、`[patch]`、`[profile]`。
4. zed 侧 `clock` 包改名 `zed_clock`（用户要求：冲突时改 zed 的包名）。
5. 新增根 `rust-toolchain.toml`、`.cargo/config.toml`（target-dir=target）。

用法：python merge_workspace.py [--apply]
"""

import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
DESKTOP = ROOT / "crates" / "desktop"
APPLY = "--apply" in sys.argv

TOOLING = ["compliance", "crates_io_client", "perf", "xtask"]

PROFILE_BLOCK = '''# -- Build profiles -----------------------------------------------------------
# dev：关闭调试信息 + strip，控制体积（zed 默认会把 exe 撑到约 2.4 GB、target 116 GB）。
# 需要完整调试信息时改用 `--profile dbg`。
[profile.dev]
split-debuginfo = "unpacked"
incremental = true
codegen-units = 16
debug = 0
strip = "symbols"

[profile.dev.package."*"]
debug = false

[profile.dev.build-override]
codegen-units = 16
split-debuginfo = "unpacked"
debug = "limited"

[profile.dbg]
inherits = "dev"
debug = "full"

[profile.dbg.build-override]
debug = "full"

[profile.dev.package]
gpui_macros = { opt-level = 3 }
derive_refineable = { opt-level = 3 }
feature_flags_macros = { opt-level = 3 }
settings_macros = { opt-level = 3 }
sqlez_macros = { opt-level = 3, codegen-units = 1 }
ui_macros = { opt-level = 3 }
util_macros = { opt-level = 3 }
quote = { opt-level = 3 }
syn = { opt-level = 3 }
proc-macro2 = { opt-level = 3 }
tree-sitter = { opt-level = 3 }
taffy = { opt-level = 3 }
resvg = { opt-level = 3 }
wasmtime = { opt-level = 3 }
cranelift-codegen = { opt-level = 3 }
wasmtime-environ = { opt-level = 3 }
wasmtime-internal-cranelift = { opt-level = 3 }
minidumper = { opt-level = 3 }
serde_json = { opt-level = 3 }
activity_indicator = { codegen-units = 1 }
assets = { codegen-units = 1 }
breadcrumbs = { codegen-units = 1 }
collections = { codegen-units = 1 }
command_palette = { codegen-units = 1 }
command_palette_hooks = { codegen-units = 1 }
edit_prediction_ui = { codegen-units = 1 }
feature_flags = { codegen-units = 1 }
file_content = { codegen-units = 1 }
file_icons = { codegen-units = 1 }
image_viewer = { codegen-units = 1 }
install_cli = { codegen-units = 1 }
journal = { codegen-units = 1 }
json_schema_store = { codegen-units = 1 }
llama_cpp = { codegen-units = 1 }
lmstudio = { codegen-units = 1 }
menu = { codegen-units = 1 }
notifications = { codegen-units = 1 }
ollama = { codegen-units = 1 }
outline = { codegen-units = 1 }
paths = { codegen-units = 1 }
prettier = { codegen-units = 1 }
project_symbols = { codegen-units = 1 }
project_bookmarks = { codegen-units = 1 }
refineable = { codegen-units = 1 }
release_channel = { codegen-units = 1 }
reqwest_client = { codegen-units = 1 }
session = { codegen-units = 1 }
sidebar = { codegen-units = 1 }
snippet = { codegen-units = 1 }
snippets_ui = { codegen-units = 1 }
telemetry_events = { codegen-units = 1 }
theme_selector = { codegen-units = 1 }
time_format = { codegen-units = 1 }
ui_input = { codegen-units = 1 }
zed_actions = { codegen-units = 1 }
'''

PATCHES = '''cpal = { git = "https://github.com/RustAudio/cpal", rev = "e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7" }
tree-sitter-language = { git = "https://github.com/tree-sitter/tree-sitter", rev = "cf5d3a63f9fa069fc32b9a73dc28830e427d5ee0" }
async-process = { git = "https://github.com/zed-industries/async-process.git", rev = "0b6d6713570af61806e1e5cb40e0f757cb93fd9d" }
async-task = { git = "https://github.com/smol-rs/async-task", rev = "41fd3359c75e221bd8b187a8ee361aa309c1714c" }
windows-capture = { git = "https://github.com/zed-industries/windows-capture.git", rev = "f0d6c1b6691db75461b732f6d5ff56eed002eeb9" }
calloop = { git = "https://github.com/zed-industries/calloop", rev = "3759371fee14c40066d64777e2a36b6ffcc22590" }
livekit = { git = "https://github.com/zed-industries/livekit-rust-sdks", rev = "fbda05eb278b4a7c5be8fc9b2a92e9b62e732236" }
libwebrtc = { git = "https://github.com/zed-industries/livekit-rust-sdks", rev = "fbda05eb278b4a7c5be8fc9b2a92e9b62e732236" }
notify = { git = "https://github.com/zed-industries/notify", rev = "d842f16b2716bd60f09caf3ae3a894237ab38f54" }
notify-types = { git = "https://github.com/zed-industries/notify", rev = "d842f16b2716bd60f09caf3ae3a894237ab38f54" }
webrtc-sys = { git = "https://github.com/zed-industries/livekit-rust-sdks", rev = "fbda05eb278b4a7c5be8fc9b2a92e9b62e732236" }
khronos-egl = { git = "https://github.com/zed-industries/khronos-egl", rev = "42214b36347b108fd9630ca6254b96dde59e04fe" }
crash-context = { git = "https://github.com/rust-minidump/minidump-writer", rev = "911b04e09b79b736cc15cbe712e83e2d3f348bb9" }
'''

LINTS = '''[workspace.lints.rust]
unexpected_cfgs = { level = "allow" }
# 合并 zed 后不再全局 deny(unsafe_code)：zed 大量 crate 使用 unsafe。
# octos 侧如需保留该约束，请在各 octos crate 单独加 [lints.rust] unsafe_code = "deny"。

[workspace.lints.clippy]
dbg_macro = "deny"
todo = "deny"
declare_interior_mutable_const = "deny"
redundant_clone = "deny"
disallowed_methods = "deny"
style = { level = "allow", priority = -1 }
type_complexity = "allow"
let_underscore_future = "allow"
single_range_in_vec_init = "allow"
too_many_arguments = "allow"
large_enum_variant = "allow"
nonminimal_bool = "allow"
'''


def main():
    root_manifest = ROOT / "Cargo.toml"
    text = root_manifest.read_text(encoding="utf-8")

    # 1) 成员列表
    members = sorted(d.name for d in (DESKTOP / "crates").iterdir() if (d / "Cargo.toml").exists())
    tooling = [name for name in TOOLING if (DESKTOP / "tooling" / name / "Cargo.toml").exists()]
    extra = ['crates/desktop/crates/%s' % name for name in members]
    extra += ['crates/desktop/tooling/%s' % name for name in tooling]
    extra += ["crates/ewfuse"]

    match = re.search(r'(members = \[\n)(.*?)(\n\])', text, re.S)
    assert match, "members block not found"
    body = match.group(2) + "".join('\n    "%s",' % item for item in extra)
    text = text[:match.start(2)] + body + text[match.end(2):]
    text = text.replace('exclude = ["crates/ewfuse"]\n', '')

    # 2) workspace.package：补 publish
    if "publish = false" not in text.split("[workspace.lints")[0]:
        text = text.replace('[workspace.package]\n',
                            '[workspace.package]\n# desktop/zed 的 crate 继承 publish/edition\npublish = false\n', 1)

    # 3) lints
    lints_start = text.find("[workspace.lints.rust]")
    assert lints_start > 0
    lints_end = text.find("[workspace.dependencies]", lints_start)
    assert lints_end > lints_start
    text = text[:lints_start] + LINTS + "\n" + text[lints_end:]

    # 4) patch
    if "windows-capture" not in text:
        marker = 'krilla = { git = "https://github.com/storytold/craft-libs", rev = "c5a1cbfb5f9049f9270955caffb5bee5997aebf7", version = "=0.8.2" }\n'
        assert marker in text
        text = text.replace(marker, marker + PATCHES)

    # 5) profiles
    profile_start = text.find("[profile.dev]")
    assert profile_start > 0
    text = text[:profile_start] + PROFILE_BLOCK

    # 6) dylint 元数据
    if "[workspace.metadata.dylint]" not in text:
        text += '\n[workspace.metadata.dylint]\nlibraries = [{ path = "crates/desktop/tooling/lints" }]\n'

    if APPLY:
        root_manifest.write_text(text, encoding="utf-8")
        print("root Cargo.toml merged: +%d desktop crates, +%d tooling, +ewfuse" % (len(members), len(tooling)))

    # 7) ewfuse manifest：去掉 [workspace] / [patch] / [profile]
    ew = ROOT / "crates" / "ewfuse" / "Cargo.toml"
    lines = ew.read_text(encoding="utf-8").splitlines(keepends=True)
    out = []
    skipping = False
    for line in lines:
        stripped = line.strip()
        if stripped == "[workspace]":
            skipping = True
            continue
        if skipping and stripped == "":
            continue
        skipping = False
        if stripped in ("[patch.crates-io]",):
            break
        out.append(line)
    # 去掉尾部空行后重写
    while out and out[-1].strip() == "":
        out.pop()
    ew_text = "".join(out) + "\n"
    if APPLY:
        ew.write_text(ew_text, encoding="utf-8")
        print("ewfuse manifest trimmed")

    # 8) 删除子 workspace 文件
    for rel in [
        "crates/desktop/Cargo.lock",
        "crates/desktop/rust-toolchain.toml",
        "crates/desktop/.cargo/config.toml",
        "crates/ewfuse/.cargo/config.toml",
        "crates/ewfuse/rust-toolchain.toml",
        "crates/ewfuse/Cargo.lock",
        "crates/desktop/Cargo.toml",
    ]:
        path = ROOT / rel
        if APPLY and path.exists():
            path.unlink()
            print("deleted", rel)

    # 9) zed clock 包改名
    clock = DESKTOP / "crates" / "clock" / "Cargo.toml"
    clock_text = clock.read_text(encoding="utf-8")
    if 'name = "clock"' in clock_text:
        clock_text = clock_text.replace('name = "clock"', 'name = "zed_clock"', 1)
        if APPLY:
            clock.write_text(clock_text, encoding="utf-8")
            print("renamed zed clock -> zed_clock")

    # 10) 根 toolchain / cargo config
    if APPLY:
        (ROOT / "rust-toolchain.toml").write_text(
            '[toolchain]\nchannel = "1.98.1-x86_64-pc-windows-gnu"\nprofile = "minimal"\n'
            'components = ["rustfmt", "clippy", "rust-src"]\ntargets = ["x86_64-pc-windows-gnu"]\n',
            encoding="utf-8")
        (ROOT / ".cargo").mkdir(exist_ok=True)
        (ROOT / ".cargo" / "config.toml").write_text(
            '[build]\ntarget-dir = "target"\n\n[net]\ngit-fetch-with-cli = true\n', encoding="utf-8")
        print("root toolchain/config written")


if __name__ == "__main__":
    main()
