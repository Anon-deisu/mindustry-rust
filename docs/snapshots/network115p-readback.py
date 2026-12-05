"""Read actual v13 network saves without loading or changing a game World.

CLI: python network115p-readback.py BEFORE AFTER CLIENT [--tile X Y]
Full rasters remain available to callers of read_save(); CLI output is compact.
"""
from pathlib import Path
import argparse
import hashlib
import json
import runpy
import struct
import zlib


Reader = runpy.run_path(str(Path(__file__).with_name("native49a-metadata-read.py")))["Reader"]
REGION_NAMES = ("meta", "patches", "content", "map", "entities", "markers", "custom")


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def grid_hash(width, height, cells):
    """Hash dimensions and row-major original content names, never saved IDs."""
    payload = json.dumps([width, height, cells], ensure_ascii=False, separators=(",", ":"))
    return sha256(payload.encode("utf-8"))


def read_save(path):
    """Return evidence, complete named rasters, and per-tile building records."""
    path = Path(path).resolve()
    compressed = path.read_bytes()
    inflater = zlib.decompressobj()
    raw = inflater.decompress(compressed) + inflater.flush()
    if not inflater.eof or inflater.unused_data or inflater.unconsumed_tail:
        raise ValueError(f"{path}: incomplete zlib stream or trailing compressed bytes")
    reader = Reader(raw)
    if reader.raw(4) != b"MSAV":
        raise ValueError(f"{path}: not MSAV")
    version = reader.num("i")
    if version != 13:
        raise ValueError(f"{path}: expected runtime save version 13, got {version}")

    regions = {}
    payloads = {}
    for name in REGION_NAMES:
        size = reader.num("i")
        if size < 0:
            raise ValueError(f"{path}: negative {name} region length")
        offset = reader.pos
        payloads[name] = reader.raw(size)
        regions[name] = {
            "offset": offset,
            "bytes": size,
            "consumed_bytes": reader.pos - offset,
            "sha256": sha256(payloads[name]),
        }
    if reader.pos != len(raw):
        raise ValueError(f"{path}: bytes remain after the seven v13 regions")

    header = Reader(payloads["content"])
    content = {}
    for _ in range(header.num("B")):
        kind, count = header.num("B"), header.num("h")
        if kind in content or count < 0:
            raise ValueError(f"{path}: duplicate content kind or negative content count")
        content[kind] = [header.utf()[0] for _ in range(count)]
    if header.pos != len(payloads["content"]):
        raise ValueError(f"{path}: content header length mismatch")
    regions["content"]["parsed_bytes"] = header.pos
    names = content[1]  # ContentType.block, not an inferred content category.

    def block_name(saved_id):
        if not 0 <= saved_id < len(names):
            raise ValueError(f"{path}: block ID {saved_id} outside content header")
        return names[saved_id]

    tiles = Reader(payloads["map"])
    width, height = tiles.num("H"), tiles.num("H")
    count = width * height
    if count == 0:
        raise ValueError(f"{path}: empty map dimensions")
    floors = []
    while len(floors) < count:
        floor, overlay = block_name(tiles.num("h")), block_name(tiles.num("h"))
        run = tiles.num("B") + 1
        if len(floors) + run > count:
            raise ValueError(f"{path}: floor/overlay RLE crosses the raster boundary")
        floors.extend([(floor, overlay)] * run)

    blocks = []
    records = []
    while len(blocks) < count:
        saved_id, flags = tiles.num("h"), tiles.num("B")
        block = block_name(saved_id)
        record = {
            "saved_block_id": saved_id,
            "flags": flags,
            "building_status": "none",
            "has_building": bool(flags & 1),
            "has_main_building_chunk": False,
        }
        if flags & 4:
            record["tile_data"] = {
                "data": tiles.num("b"),
                "floor_data": tiles.num("b"),
                "overlay_data": tiles.num("b"),
                "extra_data": tiles.num("i"),
            }
        run = 1
        if flags & 1:
            main = tiles.num("B")
            if main not in (0, 1):
                raise ValueError(f"{path}: invalid building-chunk boolean {main}")
            record["has_main_building_chunk"] = bool(main)
            record["building_status"] = "main" if main else "linked"
            if main:
                size = tiles.num("i")
                if size < 1:
                    raise ValueError(f"{path}: building chunk has no revision byte")
                offset = tiles.pos
                chunk = tiles.raw(size)
                record.update({
                    "building_revision": struct.unpack(">b", chunk[:1])[0],
                    "building_chunk_offset": regions["map"]["offset"] + offset,
                    "building_chunk_bytes": size,
                    "building_chunk_sha256": sha256(chunk),
                    "building_body_sha256": sha256(chunk[1:]),
                })
        elif not flags & 4:
            run += tiles.num("B")
        if len(blocks) + run > count:
            raise ValueError(f"{path}: block RLE crosses the raster boundary")
        blocks.extend([block] * run)
        records.extend([record] * run)
    if tiles.pos != len(payloads["map"]):
        raise ValueError(f"{path}: map region length mismatch")
    regions["map"]["parsed_bytes"] = tiles.pos
    full = [(floor, overlay, block) for (floor, overlay), block in zip(floors, blocks)]
    return {
        "file": str(path),
        "sha256": sha256(compressed),
        "compressed_bytes": len(compressed),
        "decompressed_bytes": len(raw),
        "decompressed_consumed_bytes": reader.pos,
        "version": version,
        "width": width,
        "height": height,
        "tile_count": count,
        "regions": regions,
        "content_kind_counts": {str(kind): len(entries) for kind, entries in content.items()},
        "block_content_ordinal": 1,
        "floor_overlay_sha256": grid_hash(width, height, floors),
        "floor_overlay_block_sha256": grid_hash(width, height, full),
        "main_buildings": sum(record["building_status"] == "main" for record in records),
        "linked_building_tiles": sum(record["building_status"] == "linked" for record in records),
        "floor_overlay_grid": floors,
        "block_grid": blocks,
        "tile_records": records,
    }


def tile_at(save, x, y):
    """Look up actual original block names and serialized building evidence."""
    if not (0 <= x < save["width"] and 0 <= y < save["height"]):
        raise ValueError(f"tile ({x}, {y}) outside {save['width']}x{save['height']}")
    index = y * save["width"] + x
    floor, overlay = save["floor_overlay_grid"][index]
    return {
        "x": x, "y": y, "index": index,
        "floor": floor, "overlay": overlay, "block": save["block_grid"][index],
        **save["tile_records"][index],
    }


def summarize_save(save, coordinates=((114, 84),)):
    """Omit the complete rasters while retaining their hashes and queried tiles."""
    result = {key: value for key, value in save.items()
              if key not in ("floor_overlay_grid", "block_grid", "tile_records")}
    result["tiles"] = [tile_at(save, x, y) for x, y in coordinates]
    return result


def compare_saves(before_path, after_path, client_path, coordinate=(114, 84)):
    """Read three real files and report every required network-scene comparison."""
    saves = {"before_server": read_save(before_path),
             "after_server": read_save(after_path),
             "client": read_save(client_path)}
    before, after, client = (saves[key] for key in ("before_server", "after_server", "client"))
    target = {key: tile_at(save, *coordinate) for key, save in saves.items()}
    checks = {
        "dimensions_equal": len({(save["width"], save["height"]) for save in saves.values()}) == 1,
        "before_after_floor_overlay_equal": before["floor_overlay_sha256"] == after["floor_overlay_sha256"],
        "before_client_floor_overlay_equal": before["floor_overlay_sha256"] == client["floor_overlay_sha256"],
        "after_client_floor_overlay_equal": after["floor_overlay_sha256"] == client["floor_overlay_sha256"],
        "after_client_full_block_grid_equal": after["floor_overlay_block_sha256"] == client["floor_overlay_block_sha256"],
        "target_before_air": target["before_server"]["block"] == "air" and not target["before_server"]["has_building"],
        "target_after_completed_duo": target["after_server"]["block"] == "duo" and target["after_server"]["has_main_building_chunk"],
        "target_client_completed_duo": target["client"]["block"] == "duo" and target["client"]["has_main_building_chunk"],
    }
    failures = [name for name, passed in checks.items() if not passed]
    return {
        "ok": not failures,
        "checks": checks,
        "failed_checks": failures,
        "target_coordinate": list(coordinate),
        "saves": {key: summarize_save(save, (coordinate,)) for key, save in saves.items()},
        "hash_encoding": "SHA256 of UTF-8 compact JSON [width,height,row-major original content-name tuples]",
        "scope": "Read-only v13 save grid/building evidence; not an in-game or transport test.",
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("client", type=Path)
    parser.add_argument("--tile", nargs=2, type=int, default=(114, 84), metavar=("X", "Y"))
    args = parser.parse_args()
    result = compare_saves(args.before, args.after, args.client, tuple(args.tile))
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return 0 if result["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
