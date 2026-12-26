"""Stage pinned official base schematics and Gradle's generated basepartnames.

Source: Mindustry/build.gradle generateLocales, assets/basepartnames expression.
This build-input tool does not construct or alter schematic contents.
"""
from pathlib import Path
import hashlib
import json


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def blob_sha(data):
    return hashlib.sha1(b"blob " + str(len(data)).encode("ascii") + b"\0" + data).hexdigest()


def main():
    root = Path(__file__).resolve().parents[1]
    lock = json.loads((root / "docs/upstream-lock.json").read_text(encoding="utf-8-sig"))
    tree_path = root / "reference/mindustry-tree.json"
    tree = json.loads(tree_path.read_text(encoding="utf-8-sig"))
    if tree["sha"] != lock["commit"] or tree.get("truncated", False):
        raise ValueError("Reference tree is not the complete locked source tree")
    records = {entry["path"]: entry for entry in tree["tree"] if entry["type"] == "blob"}
    source = root / "reference/Mindustry"
    gradle = (source / "build.gradle").read_bytes()
    if blob_sha(gradle) != records["build.gradle"]["sha"]:
        raise ValueError("build.gradle differs from the pinned official blob")
    prefix = "core/assets/baseparts/"
    entries = [entry for path, entry in records.items() if path.startswith(prefix)]
    inputs = []
    staged = []
    for entry in entries:
        data = (source / entry["path"]).read_bytes()
        if blob_sha(data) != entry["sha"]:
            raise ValueError("Base schematic differs from official blob: " + entry["path"])
        relative = Path(entry["path"]).relative_to("core/assets")
        inputs.append({"path": entry["path"], "git_blob_sha1": entry["sha"], "sha256": sha256(data), "size": len(data)})
        if relative.name.endswith(".msch"):
            staged.append((relative, data))
    # Java String/Gradle filename ordering uses UTF-16 code units, followed by
    # endsWith('.msch') and join('\n'), with no trailing newline.
    names = sorted((str(path.relative_to("baseparts")) for path, _ in staged),
                   key=lambda name: name.encode("utf-16-be"))
    listing = "\n".join(names).encode("utf-8")
    outputs = []
    for relative, data in staged:
        target = root / "target/assets" / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        actual = target.read_bytes()
        if actual != data:
            raise ValueError("Staged schematic differs: " + str(relative))
        outputs.append({"path": target.relative_to(root).as_posix(), "sha256": sha256(actual), "size": len(actual)})
    target = root / "target/assets/basepartnames"
    target.write_bytes(listing)
    outputs.append({"path": target.relative_to(root).as_posix(), "sha256": sha256(target.read_bytes()), "size": len(listing)})
    evidence = {
        "command": "python tools/stage_baseparts.py",
        "upstream_repository": lock["repository"],
        "source_revision": lock["commit"],
        "source_tree_sha256": sha256(tree_path.read_bytes()),
        "generator_source": {"path": "build.gradle", "git_blob_sha1": records["build.gradle"]["sha"], "sha256": sha256(gradle)},
        "tool_sha256": sha256(Path(__file__).read_bytes()),
        "schematic_count": len(names),
        "list_trailing_newline": False,
        "inputs": sorted(inputs, key=lambda item: item["path"]),
        "outputs": sorted(outputs, key=lambda item: item["path"]),
    }
    report = root / "target/verification/baseparts-staging.json"
    report.parent.mkdir(parents=True, exist_ok=True)
    report.write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"schematics": len(names), "list_sha256": sha256(listing), "evidence": report.relative_to(root).as_posix()}))


if __name__ == "__main__":
    main()
