"""Read the original MSAV only; never instantiate or mutate a game World."""
from pathlib import Path
import collections
import hashlib
import json
import re
import runpy
import struct
import zlib

Reader = runpy.run_path("target/verification/native49a-metadata-read.py")["Reader"]
source = Path("target/assets/maps/serpulo/groundZero.msav")
data = source.read_bytes()
raw = zlib.decompress(data)
reader = Reader(raw)
assert reader.raw(4) == b"MSAV"
version = reader.num("i")
assert version == 13
regions = {}
for name in ["meta", "patches", "content", "map", "entities", "markers", "custom"]:
    size = reader.num("i")
    regions[name] = {"offset": reader.pos, "size": size, "bytes": reader.raw(size)}
assert reader.pos == len(raw)

header = Reader(regions["content"]["bytes"])
headers = {}
for _ in range(header.num("B")):
    kind = header.num("B")
    headers[kind] = [header.utf()[0] for _ in range(header.num("h"))]
assert header.pos == regions["content"]["size"]
block_kind = next(kind for kind, names in headers.items() if "world-processor" in names)
names = headers[block_kind]
tiles = Reader(regions["map"]["bytes"])
width, height = tiles.num("H"), tiles.num("H")
index = 0
while index < width * height:
    tiles.num("h")
    tiles.num("h")
    index += tiles.num("B") + 1
assert index == width * height

records = []
building_count = 0
index = 0
while index < width * height:
    block, flags = tiles.num("h"), tiles.num("B")
    if flags & 4:
        tiles.raw(7)
    if flags & 1:
        if tiles.num("B"):
            length = tiles.num("i")
            chunk_start = tiles.pos
            chunk = tiles.raw(length)
            building_count += 1
            if names[block] in ["world-processor", "logic-processor", "hyper-processor", "micro-processor"]:
                hits = []
                for offset in range(4, len(chunk) - 9):
                    a, b = chunk[offset:offset + 2]
                    if a & 15 != 8 or a >> 4 > 7 or (a * 256 + b) % 31:
                        continue
                    try:
                        decoder = zlib.decompressobj()
                        plain = decoder.decompress(chunk[offset:]) + decoder.flush()
                    except zlib.error:
                        continue
                    if not decoder.eof or len(plain) < 9 or plain[0] not in [0, 1]:
                        continue
                    code_length = struct.unpack(">i", plain[1:5])[0]
                    if not 0 <= code_length <= 102400 or code_length + 9 > len(plain):
                        continue
                    compressed_length = len(chunk) - offset - len(decoder.unused_data)
                    if struct.unpack(">i", chunk[offset - 4:offset])[0] != compressed_length:
                        continue
                    code = plain[5:5 + code_length]
                    link_count = struct.unpack(">i", plain[5 + code_length:9 + code_length])[0]
                    assert link_count == 0 and len(plain) == 9 + code_length
                    hits.append({
                        "x": index % width, "y": index // width,
                        "block": names[block], "block_saved_id": block,
                        "building_revision": chunk[0],
                        "building_chunk_offset": regions["map"]["offset"] + chunk_start,
                        "building_chunk_bytes": length,
                        "compressed_offset": regions["map"]["offset"] + chunk_start + offset,
                        "compressed_bytes": compressed_length,
                        "logic_version": plain[0], "links": link_count,
                        "code_sha256": hashlib.sha256(code).hexdigest(), "code": code,
                    })
                assert len(hits) == 1
                records.extend(hits)
    elif not flags & 4:
        index += tiles.num("B")
    index += 1
assert index == width * height and tiles.pos == regions["map"]["size"]

unsupported = {
    "query", "spawn", "bullet", "weathersense", "weatherset", "spawnwave", "setrule",
    "message", "cutscene", "explosion", "sync", "clientdata", "setprop", "playsound",
    "playmusic", "setmarker", "makemarker", "localeprint",
}
output = Path(__file__).parent
for record in records:
    code = record.pop("code")
    record["opcodes"] = dict(collections.Counter(
        line.split()[0] for line in code.decode("utf8").splitlines()
        if line.strip() and not line.lstrip().startswith("#")
    ))
    record["unsupported_113c"] = sorted(set(record["opcodes"]) & unsupported)
    record["mlog_file"] = f"world-processor-{record['x']}-{record['y']}.mlog"
    (output / record["mlog_file"]).write_bytes(code)

planet_path = Path("target/assets/planets/serpulo.json")
planet_text = planet_path.read_text(encoding="utf8")
sector = int(re.search(r'(?:"groundZero"|groundZero)\s*:\s*(-?\d+)', planet_text).group(1))
result = {
    "map_file": source.as_posix(), "map_sha256": hashlib.sha256(data).hexdigest(),
    "save_version": version, "dimensions": [width, height],
    "all_buildings": building_count, "logic_buildings": len(records),
    "regions": {name: {key: value for key, value in region.items() if key != "bytes"}
                for name, region in regions.items()},
    "planet_data_file": planet_path.as_posix(),
    "planet_data_sha256": hashlib.sha256(planet_path.read_bytes()).hexdigest(),
    "groundzero_sector_from_official_planet_data": sector,
    "processors": records,
    "unsupported_opcodes_113c": sorted(set().union(*(set(r["unsupported_113c"]) for r in records))),
    "parse_source": "SaveIO v13 regions; SaveVersion.read_map_format; LogicBlock.decompress; no World instantiated",
}
(output / "evidence.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf8")
print(json.dumps(result, ensure_ascii=False, indent=2))
