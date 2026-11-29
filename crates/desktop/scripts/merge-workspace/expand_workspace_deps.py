#!/usr/bin/env python3
"""把 desktop 各 crate 的 `.workspace = true` 依赖展开为显式依赖（合并 workspace 第 1 步）。

用法：
    python expand_workspace_deps.py            # 预演（只统计，不写文件）
    python expand_workspace_deps.py --apply    # 应用

说明：
- 规格来自 `crates/desktop/Cargo.toml` 的 `[workspace.dependencies]`；
- `path` 依赖按目标 crate 所在目录重写为相对路径；
- 支持四种写法：`dep.workspace = true`、`dep = { workspace = true, ... }`、多行 inline、引号 key；
- `edition.workspace` / `publish.workspace` 等 package 字段保持不变（由根 workspace 提供）；
- zed 侧 `clock` 包在合并时改名为 `zed_clock`（按用户要求：冲突时改 zed 的包名），
  因此所有指向 `crates/clock` 的依赖会加 `package = "zed_clock"`。
"""

import os
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]          # E:\Rust\octos
DESKTOP = ROOT / "crates" / "desktop"
DESKTOP_MANIFEST = DESKTOP / "Cargo.toml"
APPLY = "--apply" in sys.argv

PACKAGE_FIELDS = {
    "edition", "publish", "version", "license", "authors", "repository",
    "rust-version", "description", "homepage", "documentation",
}
RENAMED_PACKAGES = {
    # desktop 旧 spec path -> 新 package 名（合并后 zed 侧改名）
    "crates/clock": "zed_clock",
}

dot_re = re.compile(r'^(\s*)([A-Za-z0-9_-]+)\.workspace\s*=\s*true\s*$')
inline_head_re = re.compile(
    r'^([ \t]*)([A-Za-z0-9_-]+)[ \t]*=[ \t]*\{[ \t]*"?workspace"?[ \t]*=[ \t]*true\b'
)


def fmt(value):
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, list):
        return "[" + ", ".join('"%s"' % item for item in value) + "]"
    return '"%s"' % value


def parse_extras(inner):
    out = {}
    for match in re.finditer(r'"?optional"?\s*=\s*(true|false)', inner):
        out["optional"] = match.group(1) == "true"
    for match in re.finditer(r'"?default-features"?\s*=\s*(true|false)', inner):
        out["default-features"] = match.group(1) == "true"
    for match in re.finditer(r'"?package"?\s*=\s*"([^"]+)"', inner):
        out["package"] = match.group(1)
    for match in re.finditer(r'"?features"?\s*=\s*\[(.*?)\]', inner, re.S):
        out["features"] = re.findall(r'"([^"]+)"', match.group(1))
    return out


def render(key, member_dir, extras, workspace_deps):
    spec = workspace_deps[key]
    merged = {}
    if isinstance(spec, str):
        merged["version"] = spec
    else:
        for name, value in spec.items():
            if name != "path":
                merged[name] = value
        if "path" in spec:
            target = (DESKTOP / spec["path"]).resolve()
            merged["path"] = os.path.relpath(target, member_dir.resolve()).replace("\\", "/")
            renamed = RENAMED_PACKAGES.get(spec["path"])
            if renamed:
                merged["package"] = renamed
    for name, value in extras.items():
        if name == "features":
            merged["features"] = sorted(set(merged.get("features", [])) | set(value))
        else:
            merged[name] = value
    order = ["path"] + [name for name in merged if name != "path"]
    return "{ " + ", ".join("%s = %s" % (name, fmt(merged[name])) for name in order if name in merged) + " }"


def rewrite_manifest(manifest, workspace_deps):
    member_dir = manifest.parent
    text = manifest.read_text(encoding="utf-8")
    changed = 0
    lines = text.splitlines(keepends=True)
    out = []
    index = 0
    while index < len(lines):
        line = lines[index]
        stripped = line.rstrip("\r\n")

        match = dot_re.match(stripped)
        if match:
            key = match.group(2)
            if key not in PACKAGE_FIELDS and key in workspace_deps:
                out.append("%s%s = %s\n" % (match.group(1), key, render(key, member_dir, {}, workspace_deps)))
                changed += 1
            else:
                out.append(line)
            index += 1
            continue

        match = inline_head_re.match(stripped)
        if match:
            key = match.group(2)
            if key in PACKAGE_FIELDS or key not in workspace_deps:
                out.append(line)
                index += 1
                continue
            # 在原始文本里从 '{' 开始做括号匹配（支持多行 features）
            joined = "".join(lines)
            offset = sum(len(part) for part in lines[:index]) + match.start(0) + line.find("{")
            brace = joined.find("{", match.start(0) + sum(len(part) for part in lines[:index]))
            depth = 0
            cursor = brace
            while cursor < len(joined):
                if joined[cursor] == "{":
                    depth += 1
                elif joined[cursor] == "}":
                    depth -= 1
                    if depth == 0:
                        break
                cursor += 1
            inner = joined[brace + 1:cursor]
            newline = joined.find("\n", cursor)
            if newline == -1:
                newline = len(joined)
            out.append("%s%s = %s\n" % (match.group(1), key, render(key, member_dir, parse_extras(inner), workspace_deps)))
            changed += 1
            index = joined[:newline].count("\n") + 1
            continue

        out.append(line)
        index += 1

    if changed and APPLY:
        manifest.write_text("".join(out), encoding="utf-8")
    return changed


def main():
    raw = DESKTOP_MANIFEST.read_bytes().decode("utf-8-sig")
    workspace_deps = tomllib.loads(raw)["workspace"]["dependencies"]

    manifests = sorted((DESKTOP / "crates").glob("*/Cargo.toml"))
    manifests += [DESKTOP / "tooling" / name / "Cargo.toml"
                  for name in ("compliance", "corgi", "crates_io_client", "perf", "xtask")]
    manifests = [m for m in manifests if m.exists()]

    total, files = 0, 0
    for manifest in manifests:
        changed = rewrite_manifest(manifest, workspace_deps)
        if changed:
            files += 1
            total += changed
            print("rewrite %-28s %4d deps" % (manifest.parent.name, changed))
    print("TOTAL:", total, "deps in", files, "files", "(applied)" if APPLY else "(dry-run)")

    if not APPLY:
        return

    # 校验：除 [lints] workspace = true 与 package 字段外，不应再有 workspace 继承
    residual = []
    for manifest in manifests:
        for number, line in enumerate(manifest.read_text(encoding="utf-8").splitlines(), 1):
            stripped = line.strip()
            if "workspace = true" in stripped or re.search(r'workspace"?\s*=\s*true', stripped):
                if stripped in ("workspace = true",):
                    continue  # [lints] 的 workspace = true
                if re.match(r'^(edition|publish|version|license|authors|repository|rust-version)\.workspace', stripped):
                    continue
                residual.append((str(manifest.relative_to(ROOT)), number, stripped))
    if residual:
        print("RESIDUAL workspace inheritance:", len(residual))
        for item in residual[:20]:
            print("  ", item)
        sys.exit(1)
    print("no residual workspace inheritance (except [lints] and package fields)")


if __name__ == "__main__":
    main()
