#!/usr/bin/env python3
"""Record every pinned upstream file and evidence-backed Rust port coverage."""

from __future__ import annotations

import argparse
import base64
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
from urllib.parse import quote


ROOT = Path(__file__).resolve().parent.parent
REPOSITORY = "https://github.com/Anuken/Mindustry"
JAVA_REFERENCE = re.compile(
    r"(?<![\w/-])(?:core|desktop|annotations|android|ios|tests|tools|server)/[^\s`,;]+\.java"
)
SOURCE_COMMENT = re.compile(r"^\s*//\s*Source:\s*(.*)$", re.MULTILINE)
ARC_REFERENCE = re.compile(r"(?<![\w/-])Arc/([^\s`,;]+\.java)")
PACKAGE_NAMES = {"async": "asyncs", "mod": "modding", "type": "type_"}


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def git_blob_sha1(data: bytes) -> str:
    return hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest()


def snake_case(name: str) -> str:
    name = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", name)
    return re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", name).lower()


def suggested_target(path: str) -> str:
    parts = path.removesuffix(".java").split("/")
    source_module = parts[0]
    src_index = parts.index("src")
    names = parts[src_index + 1 :]
    if names[0] == "mindustry":
        names = names[1:]
    if source_module == "core":
        crate = "mindustry"
    elif source_module == "desktop":
        crate = "desktop"
    else:
        crate = source_module
    names = [PACKAGE_NAMES.get(name, snake_case(name)) for name in names]
    return f"crates/{crate}/src/{'/'.join(names)}.rs"


def classify(path: str) -> str:
    if path.endswith(".java"):
        return "java"
    if "/assets/" in f"/{path}" or "/assets-raw/" in f"/{path}":
        return "asset"
    if "license" in Path(path).name.lower() or "notice" in Path(path).name.lower():
        return "license"
    return "other"


def module(path: str) -> str:
    prefix = "core/src/mindustry/"
    if path.startswith(prefix):
        remaining = path.removeprefix(prefix)
        return "core/" + (remaining.split("/")[0] if "/" in remaining else "root")
    return path.split("/")[0]


def rust_mappings(pattern: re.Pattern = JAVA_REFERENCE, source_files: dict[str, str] | None = None,
                  source_root: Path = ROOT,
                  non_file_references: list[dict[str, str]] | None = None) -> tuple[dict[str, list[str]], int]:
    mapped: dict[str, list[str]] = defaultdict(list)
    rust_files = sorted((source_root / "crates").rglob("*.rs")) if source_files is None else [
        source_root / path for path in sorted(source_files) if path.endswith(".rs")
    ]
    for rust_file in rust_files:
        contents = rust_file.read_text(encoding="utf-8-sig")
        for comment in SOURCE_COMMENT.findall(contents):
            for source in pattern.findall(comment):
                if any(character in source for character in "*?[]{}"):
                    if non_file_references is not None:
                        non_file_references.append({
                            "rust_path": rust_file.relative_to(source_root).as_posix(),
                            "source_expression": source,
                            "reason": "package_or_wildcard_scope_is_not_an_individual_source_file",
                        })
                    continue
                mapped[source].append(rust_file.relative_to(source_root).as_posix())
    return {source: sorted(set(paths)) for source, paths in mapped.items()}, len(rust_files)


def write_arc_manifest(tree: dict, upstream: dict, source_files: dict[str, str] | None,
                       source_scope: dict, source_root: Path) -> None:
    if tree["truncated"] or tree["sha"] != upstream["commit"]:
        raise ValueError("Arc Git tree is truncated or differs from the pinned revision")
    blobs = sorted((entry for entry in tree["tree"] if entry["type"] == "blob"), key=lambda entry: entry["path"])
    non_file_references = []
    mappings, _ = rust_mappings(ARC_REFERENCE, source_files, source_root, non_file_references)
    unknown = sorted(set(mappings) - {entry["path"] for entry in blobs})
    if unknown:
        raise ValueError(f"Arc Source comments refer to absent files: {unknown}")
    files = []
    for blob in blobs:
        path = ROOT / "reference" / "Arc" / blob["path"]
        data = path.read_bytes() if path.is_file() else None
        observed = git_blob_sha1(data) if data is not None else None
        source_state = "missing" if data is None else "matching" if observed == blob["sha"] else "mismatch"
        kind = classify(blob["path"])
        entry = {
            "path": blob["path"],
            "kind": kind,
            "bytes": blob["size"],
            "git_blob_sha1": blob["sha"],
            "source_state": source_state,
            "sha256": hashlib.sha256(data).hexdigest() if source_state == "matching" else None,
            "status": "unported" if kind == "java" else "reference_only",
        }
        if kind == "java":
            entry["rust_sources"] = mappings.get(blob["path"], [])
            if entry["rust_sources"]:
                entry["status"] = "partial"
        if source_state == "mismatch":
            entry["observed_git_blob_sha1"] = observed
        files.append(entry)
    manifest = {
        "schema_version": 1,
        "upstream": upstream,
        "rust_source_scope": source_scope,
        "non_file_source_references": non_file_references,
        "files": files,
    }
    (ROOT / "docs" / "arc-manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(f"Arc {upstream['commit']}; inventoried {len(files)} dependency files")


def fetch_arc_sources(paths: list[str], tree: dict, upstream: dict, proxy: str | None) -> None:
    blobs = {entry["path"]: entry for entry in tree["tree"] if entry["type"] == "blob"}
    credentials = subprocess.run(
        ["git", "credential", "fill"],
        input="protocol=https\nhost=github.com\n\n",
        text=True,
        capture_output=True,
        check=True,
    )
    fields = dict(line.split("=", 1) for line in credentials.stdout.splitlines() if "=" in line)
    config = (
        f'header = "Authorization: Bearer {fields["password"]}"\n'
        'header = "Accept: application/vnd.github+json"\n'
        'user-agent = "mindustry-rust-inventory"\n'
    )
    for path in paths:
        entry = blobs[path]
        target = ROOT / "reference" / "Arc" / path
        target.parent.mkdir(parents=True, exist_ok=True)
        metadata_file = target.with_name(target.name + ".api.json")
        url = f"https://api.github.com/repos/Anuken/Arc/contents/{quote(path)}?ref={upstream['commit']}"
        command = ["curl.exe", "--http1.1", "-f", "-sS", "-L", "--compressed",
                   "--connect-timeout", "15", "--max-time", "180", "--config", "-", "--output", str(metadata_file)]
        if proxy is not None:
            command.extend(["--proxy", proxy])
        command.append(url)
        subprocess.run(
            command,
            input=config,
            text=True,
            check=True,
        )
        metadata = json.loads(metadata_file.read_text(encoding="utf-8"))
        data = base64.b64decode(metadata["content"])
        observed = git_blob_sha1(data)
        if observed != metadata["sha"] or observed != entry["sha"]:
            raise ValueError(f"Downloaded Arc source differs from the official tree: {path}")
        target.write_bytes(data)
        print(f"Fetched and verified Arc/{path}: {observed}", flush=True)


def render_summary(manifest: dict) -> str:
    java = [item for item in manifest["files"] if item["kind"] == "java"]
    packages: dict[str, Counter] = defaultdict(Counter)
    for item in java:
        packages[module(item["path"])][item["status"]] += 1
    totals = Counter(item["status"] for item in java)
    lines = [
        "# 逐文件移植状态",
        "",
        "由 `python tools/port_inventory.py` 生成；本表不是游戏功能验收报告。",
        "",
        f"- 上游：{REPOSITORY}",
        f"- 固定提交：`{manifest['upstream']['commit']}`",
        f"- 上游跟踪文件：{len(manifest['files'])}",
        f"- 本地源码状态：{dict(sorted(Counter(item['source_state'] for item in manifest['files']).items()))}",
        f"- Java 源文件：{len(java)}（包括平台入口、工具和上游测试源码）",
        f"- Rust 源文件：{manifest['rust_source_files']}",
        f"- Rust 盘点范围：`{manifest['rust_source_scope']['mode']}`" + (
            f"（`{manifest['rust_source_scope']['snapshot']}`）"
            if manifest['rust_source_scope']['mode'] == 'explicit_snapshot' else ""
        ),
        f"- 未移植：{totals['unported']}；部分移植：{totals['partial']}；逐文件验收通过：{totals['ported']}",
        "",
        "`partial` 仅表示 Rust 文件通过 `// Source: ...` 声明了对应实现，不代表完整功能或编译通过。",
        "Rust 文件来源关联不等于被 Cargo 编译：未接入 `mod` 树的文件也只记录为 `partial`。",
        "`ported` 必须有绑定上游及 Rust 文件 SHA256 的人工验收记录；不由文件存在、编译或映射数量推断。",
        "非 Java 文件保留为 `reference_only`，不计入 Rust 源码完成率。",
        f"包级/通配来源说明：{len(manifest['non_file_source_references'])} 条，单列为 `non_file_source_references`，不展开为逐文件映射。",
        "",
        "| 上游模块 | Java 文件 | 未移植 | 部分移植 | 验收通过 |",
        "| --- | ---: | ---: | ---: | ---: |",
    ]
    for name, counts in sorted(packages.items()):
        lines.append(
            f"| {name} | {sum(counts.values())} | {counts['unported']} | "
            f"{counts['partial']} | {counts['ported']} |"
        )
    lines.extend(
        [
            "",
            "完整逐文件路径、内容哈希、建议目标与实际 Rust 关联见 `port-manifest.json`。",
            "建议目标只是分工导航，实际关联以源码注释为准。",
            "",
        ]
    )
    return "\n".join(lines)


def stage_generated_indexes(upstream: Path, output: Path, staged: list[dict]) -> list[dict]:
    # Source: pinned Mindustry build.gradle, generateLocales closure. These
    # files are build outputs, so they do not appear in the tracked asset tree.
    baseparts = sorted(
        entry["path"].removeprefix("baseparts/") for entry in staged
        if entry["path"].startswith("baseparts/")
        and "/" not in entry["path"].removeprefix("baseparts/")
        and entry["path"].endswith(".msch")
    )
    bundles = sorted(
        entry["path"].removeprefix("bundles/") for entry in staged
        if entry["path"].startswith("bundles/")
        and "/" not in entry["path"].removeprefix("bundles/")
    )
    locales = "en\n" + "".join(
        name[len("bundle") + 1:name.rindex(".")] + "\n"
        for name in bundles if name not in ("bundle.properties", "global.properties")
    )
    generated = []
    for relative, text in (("basepartnames", "\n".join(baseparts)), ("locales", locales)):
        target = output / relative
        target.write_bytes(text.encode("utf-8"))
        generated.append({
            "path": relative,
            "source": "build.gradle:generateLocales",
            "generator_source_sha256": sha256(upstream / "build.gradle"),
            "sha256": sha256(target),
            "inputs": baseparts if relative == "basepartnames" else bundles,
        })
    return generated


def stage_assets(manifest: dict, upstream: Path, output: Path, platform: str) -> None:
    prefixes = {"core/assets/": "", "core/assets-raw/sprites/": "sprites-raw/"}
    selected = []
    excluded = []
    for entry in manifest["files"]:
        for source_prefix, target_prefix in prefixes.items():
            if entry["path"].startswith(source_prefix):
                if platform == "windows" and entry["path"] == "core/assets/icons/icon.icns":
                    excluded.append({
                        "source": entry["path"],
                        "git_blob_sha1": entry["git_blob_sha1"],
                        "reason": "macOS application bundle icon; not part of the Windows runtime asset package",
                    })
                    continue
                selected.append((entry, target_prefix + entry["path"].removeprefix(source_prefix)))
    unavailable = [entry["path"] for entry, _ in selected if entry["source_state"] != "matching"]
    if unavailable:
        raise ValueError(f"Cannot stage assets with missing or mismatched official sources: {unavailable}")
    staged = []
    for entry, relative in selected:
        target = output / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(upstream / entry["path"], target)
        staged.append({"path": relative, "source": entry["path"], "sha256": entry["sha256"]})
    generated = stage_generated_indexes(upstream, output, staged)
    notices = []
    for name in ["LICENSE", "NOTICE", "docs/licenses/ARC-LICENSE", "docs/licenses/SOURCES.json"]:
        target = output / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, target)
        notices.append({"path": name, "sha256": sha256(target)})
    (output / "upstream-assets.json").write_text(
        json.dumps({"upstream": manifest["upstream"], "asset_platform": platform, "files": staged,
                    "generated": generated, "notices": notices, "excluded": excluded}, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    print(f"Staged {len(staged)} official assets and {len(generated)} generated indexes in {output}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--upstream", type=Path, default=ROOT / "reference" / "Mindustry")
    parser.add_argument("--tree", type=Path, default=ROOT / "reference" / "mindustry-tree.json")
    parser.add_argument("--head", type=Path, default=ROOT / "reference" / "mindustry-head.json")
    parser.add_argument("--arc-tree", type=Path, default=ROOT / "reference" / "arc-tree.json")
    parser.add_argument("--fetch-arc", action="append", metavar="SOURCE_PATH")
    parser.add_argument("--proxy", metavar="URL", help="Explicit curl proxy for --fetch-arc")
    parser.add_argument("--source-snapshot", type=Path, help="Only inventory Rust files listed in this build snapshot JSON")
    parser.add_argument("--source-root", type=Path, default=ROOT, help="Read Rust/Cargo implementation files from this snapshot directory")
    parser.add_argument("--stage-assets", type=Path, metavar="DIRECTORY")
    parser.add_argument("--asset-platform", choices=["all", "windows"], default="all")
    args = parser.parse_args()
    source_root = args.source_root.resolve()
    upstream = args.upstream.resolve()
    tree = json.loads(args.tree.read_text(encoding="utf-8-sig"))
    head = json.loads(args.head.read_text(encoding="utf-8-sig"))
    arc_tree = json.loads(args.arc_tree.read_text(encoding="utf-8-sig"))
    if tree["truncated"]:
        raise ValueError("The official Git tree is truncated")
    commit = head["sha"]
    if tree["sha"] not in {commit, head["commit"]["tree"]["sha"]}:
        raise ValueError("The official Git tree does not belong to the pinned commit")
    blobs = sorted((entry for entry in tree["tree"] if entry["type"] == "blob"), key=lambda entry: entry["path"])
    tracked = [entry["path"] for entry in blobs]
    lock_path = ROOT / "docs" / "upstream-lock.json"
    if lock_path.exists():
        lock = json.loads(lock_path.read_text(encoding="utf-8"))
        if lock["commit"] != commit:
            raise ValueError(f"Upstream HEAD {commit} differs from pinned {lock['commit']}")
    else:
        lock = {
            "repository": REPOSITORY,
            "commit": commit,
            "commit_date": head["commit"]["committer"]["date"],
            "git_tree": head["commit"]["tree"]["sha"],
            "tree_api_url": f"https://api.github.com/repos/Anuken/Mindustry/git/trees/{commit}?recursive=1",
            "dependencies": {
                "arc": {
                    "repository": "https://github.com/Anuken/Arc",
                    "commit": arc_tree["sha"],
                    "tree_api_url": f"https://api.github.com/repos/Anuken/Arc/git/trees/{arc_tree['sha']}?recursive=1",
                }
            },
        }
        lock_path.parent.mkdir(parents=True, exist_ok=True)
        lock_path.write_text(json.dumps(lock, indent=2) + "\n", encoding="utf-8")
    if arc_tree["truncated"] or arc_tree["sha"] != lock["dependencies"]["arc"]["commit"]:
        raise ValueError("Arc Git tree is truncated or differs from the pinned revision")
    if args.fetch_arc:
        fetch_arc_sources(args.fetch_arc, arc_tree, lock["dependencies"]["arc"], args.proxy)
    source_files = None
    source_scope = {"mode": "worktree"}
    if args.source_snapshot is not None:
        snapshot_path = args.source_snapshot.resolve()
        snapshot = json.loads(snapshot_path.read_text(encoding="utf-8-sig"))
        source_files = snapshot["files"]
        for source_path, expected in source_files.items():
            if sha256(source_root / source_path) != expected:
                raise ValueError(f"Current source differs from the selected build snapshot: {source_path}")
        source_scope = {
            "mode": "explicit_snapshot",
            "snapshot": snapshot_path.relative_to(ROOT).as_posix(),
            "sha256": sha256(snapshot_path),
            "files": source_files,
            "source_root": str(source_root),
        }
    reviews = json.loads((ROOT / "docs" / "port-reviews.json").read_text(encoding="utf-8"))
    non_file_references = []
    mappings, rust_count = rust_mappings(source_files=source_files, source_root=source_root,
                                       non_file_references=non_file_references)
    tracked_set = set(tracked)
    unknown = sorted(set(mappings) - tracked_set)
    if unknown:
        raise ValueError(f"Source comments refer to files absent from pinned upstream: {unknown}")
    files = []
    for blob in blobs:
        path = blob["path"]
        absolute = upstream / path
        kind = classify(path)
        local_data = absolute.read_bytes() if absolute.is_file() else None
        observed_blob = git_blob_sha1(local_data) if local_data is not None else None
        source_state = "missing" if local_data is None else "matching" if observed_blob == blob["sha"] else "mismatch"
        entry = {
            "path": path,
            "kind": kind,
            "bytes": blob["size"],
            "git_blob_sha1": blob["sha"],
            "source_state": source_state,
            "sha256": hashlib.sha256(local_data).hexdigest() if source_state == "matching" else None,
            "status": "unported" if kind == "java" else "reference_only",
        }
        if source_state == "mismatch":
            entry["observed_git_blob_sha1"] = observed_blob
        if kind == "java":
            entry["suggested_rust_target"] = suggested_target(path)
            entry["rust_sources"] = mappings.get(path, [])
            if entry["rust_sources"]:
                entry["status"] = "partial"
            if path in reviews:
                review = reviews[path]
                if source_state != "matching":
                    raise ValueError(f"Review requires the exact official source: {path}")
                if review["upstream_sha256"] != entry["sha256"]:
                    raise ValueError(f"Outdated upstream review: {path}")
                if not review["reviewed_by"] or not review["evidence"]:
                    raise ValueError(f"Review lacks reviewer or evidence: {path}")
                for module_path, expected in review["module_tree_sha256"].items():
                    if sha256(source_root / module_path) != expected:
                        raise ValueError(f"Module inclusion changed since review: {module_path}")
                if set(review["rust_sha256"]) != set(entry["rust_sources"]):
                    raise ValueError(f"Review does not cover actual Rust sources: {path}")
                if not review["rust_sha256"]:
                    raise ValueError(f"Review has no Rust implementation: {path}")
                for rust_path, expected in review["rust_sha256"].items():
                    if sha256(source_root / rust_path) != expected:
                        raise ValueError(f"Outdated Rust review: {rust_path}")
                entry["status"] = "ported"
                entry["review"] = review
        files.append(entry)
    unknown_reviews = sorted(set(reviews) - {entry["path"] for entry in files if entry["kind"] == "java"})
    if unknown_reviews:
        raise ValueError(f"Reviews refer to non-Java or absent files: {unknown_reviews}")
    manifest = {
        "schema_version": 1,
        "upstream": lock,
        "rust_source_files": rust_count,
        "rust_source_scope": source_scope,
        "non_file_source_references": non_file_references,
        "files": files,
    }
    output = ROOT / "docs" / "port-manifest.json"
    output.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (ROOT / "docs" / "PORT_STATUS.md").write_text(render_summary(manifest), encoding="utf-8")
    java_status = Counter(entry["status"] for entry in files if entry["kind"] == "java")
    print(f"Pinned {commit}; inventoried {len(files)} files; Java: {dict(sorted(java_status.items()))}")
    write_arc_manifest(arc_tree, lock["dependencies"]["arc"], source_files, source_scope, source_root)
    if args.stage_assets is not None:
        stage_assets(manifest, upstream, args.stage_assets.resolve(), args.asset_platform)


if __name__ == "__main__":
    main()
