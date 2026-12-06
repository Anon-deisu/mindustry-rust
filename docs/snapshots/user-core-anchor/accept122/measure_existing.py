"""Measure existing native captures only; never starts or modifies the game."""
from pathlib import Path
import hashlib
import json
import struct
import zlib

ROOT = Path(__file__).resolve().parents[4]
EVIDENCE = ROOT / "target/verification/user-core-anchor"
OUT = Path(__file__).resolve().parent


def read_png(path):
    raw = path.read_bytes()
    width, height, depth, color, compression, filtering, interlace = struct.unpack(
        ">IIBBBBB", raw[16:29]
    )
    assert depth == 8 and color in (2, 6) and interlace == 0
    channels = 3 if color == 2 else 4
    compressed = bytearray()
    cursor = 8
    while cursor < len(raw):
        length = int.from_bytes(raw[cursor:cursor + 4], "big")
        if raw[cursor + 4:cursor + 8] == b"IDAT":
            compressed.extend(raw[cursor + 8:cursor + 8 + length])
        cursor += length + 12
    decoded = zlib.decompress(compressed)
    stride = width * channels
    previous = bytearray(stride)
    rows = []
    cursor = 0
    for _ in range(height):
        filter_type = decoded[cursor]
        cursor += 1
        row = bytearray(decoded[cursor:cursor + stride])
        cursor += stride
        for x in range(stride):
            left = row[x - channels] if x >= channels else 0
            up = previous[x]
            upper_left = previous[x - channels] if x >= channels else 0
            if filter_type == 0:
                predictor = 0
            elif filter_type == 1:
                predictor = left
            elif filter_type == 2:
                predictor = up
            elif filter_type == 3:
                predictor = (left + up) // 2
            else:
                assert filter_type == 4
                estimate = left + up - upper_left
                a, b, c = abs(estimate - left), abs(estimate - up), abs(estimate - upper_left)
                predictor = left if a <= b and a <= c else up if b <= c else upper_left
            row[x] = (row[x] + predictor) & 255
        rows.append(bytes(row) if channels == 3 else bytes(v for x in range(width) for v in row[x * 4:x * 4 + 3]))
        previous = row
    return width, height, rows


def match_translation(reference, actual, box):
    x, y, width, height = box
    template = [reference[y + dy][x * 3:(x + width) * 3] for dy in range(height)]
    best = []
    score = -1
    for dy in range(-3, 4):
        for dx in range(-400, 51):
            current = sum(
                sum(a == b for a, b in zip(template[row], actual[y + dy + row][(x + dx) * 3:(x + dx + width) * 3]))
                for row in range(height)
            )
            if current > score:
                score, best = current, [[dx, dy]]
            elif current == score:
                best.append([dx, dy])
    return {"best_translations_px": best, "equal_rgb_channels": score, "total_rgb_channels": width * height * 3}


record = {
    "purpose": "Re-evaluate existing 115t real WASD captures; original OCR missed the visible copper icon and 200 label.",
    "coordinates": "PNG physical pixels, x right, y down",
    "core_patch_xywh": [632, 480, 24, 20],
    "inventory_icon_patch_xywh": [746, 503, 30, 22],
    "runs": [],
}
for directory in ("native115t-core-visible", "native115t-core-edge"):
    run_dir = EVIDENCE / directory
    old_run = json.loads((run_dir / "run.json").read_text())
    _, _, reference = read_png(run_dir / "before.png")
    entry = {"directory": str(run_dir.relative_to(ROOT)).replace("\\", "/"), "pid": old_run["pid"], "exit_code": old_run["exit_code"], "executable_sha256": old_run["exe_sha256"], "captures": []}
    for label in ("before", "moving", "after", "returned"):
        path = run_dir / (label + ".png")
        width, height, rows = read_png(path)
        core = match_translation(reference, rows, record["core_patch_xywh"])
        inventory = match_translation(reference, rows, record["inventory_icon_patch_xywh"])
        assert len(core["best_translations_px"]) == 1
        assert len(inventory["best_translations_px"]) == 1
        core_shift = core["best_translations_px"][0]
        inventory_shift = inventory["best_translations_px"][0]
        entry["captures"].append({"label": label, "sha256": hashlib.sha256(path.read_bytes()).hexdigest(), "size": [width, height], "core": core, "inventory": inventory, "relative_displacement_px": [inventory_shift[i] - core_shift[i] for i in range(2)]})
    record["runs"].append(entry)

(OUT / "existing-frame-measurement.json").write_text(json.dumps(record, indent=2) + "\n")
print(json.dumps(record, indent=2))
