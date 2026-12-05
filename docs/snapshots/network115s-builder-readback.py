"""Read-only extraction of real 115s PayloadSource configuration and Evoke units.

CLI: python network115s-builder-readback.py EMITTED AFTER CLIENT [--source X Y]
The existing network115p-readback.py remains the complete Duo/grid comparator.
No game, socket, World creation, generated sample, or save mutation occurs here.
"""
from pathlib import Path
import argparse
import json
import math
import runpy
import zlib


GRID = runpy.run_path(str(Path(__file__).with_name("network115p-readback.py")))
Reader = GRID["Reader"]
SOURCE_ROOT = "target/verification/diagnostic115s-src/crates/mindustry/src/"
PAYLOAD_CLASS_NAMES = {"PayloadUnit", "mega", "quad", "oct", "evoke", "incite", "emanate"}
SOURCE_FACTS = {
    "evoke": {"runtime_unit_id": 58, "name": "evoke", "entity_class": 5, "revision": 7},
    "payload_source": {"runtime_block_id": 416, "name": "payload-source", "revision": 1},
    "evoke_source_factory": {"kind": "Builder", "always_flee": True, "flee_range": 500.0, "only_assist": False},
    "references": [
        SOURCE_ROOT + "content/unit_types.rs:104,2216-2224,2245-2246",
        SOURCE_ROOT + "io/entity_save.rs:147,228-310,323-415",
        SOURCE_ROOT + "io/entity_schema.rs:665-687",
        SOURCE_ROOT + "io/save_legacy.rs:72-106",
        SOURCE_ROOT + "io/save_version.rs:424-439,477-492",
        SOURCE_ROOT + "world/blocks/payloads/payload_source.rs:138,163-181,214-253",
        SOURCE_ROOT + "world/blocks/payloads/state_io.rs:69-71,178-188",
        SOURCE_ROOT + "io/building_save.rs:107-167",
    ],
}


def count(reader, kind="i"):
    value = reader.num(kind)
    if value < 0:
        raise ValueError(f"negative count {value} at byte {reader.pos}")
    return value


def boolean(reader):
    value = reader.num("B")
    if value not in (0, 1):
        raise ValueError(f"invalid boolean {value} at byte {reader.pos - 1}")
    return bool(value)


def content_name(content, kind, saved_id):
    names = content[kind]
    if not 0 <= saved_id < len(names):
        raise ValueError(f"saved content ID {kind}:{saved_id} outside header")
    return names[saved_id]


def object_value(reader):
    """TypeIO object framing used by team reconstruction plans, not live plans."""
    tag = reader.num("B")
    if tag == 0:
        value = None
    elif tag in (1, 12, 17):
        value = reader.num("i")
    elif tag == 2:
        value = reader.num("q")
    elif tag == 3:
        value = reader.num("f")
    elif tag == 4:
        value = reader.utf()[0] if boolean(reader) else None
    elif tag in (5, 9):
        value = [reader.num("B"), reader.num("h")]
    elif tag in (6, 21):
        value = [reader.num("i") for _ in range(count(reader, "h"))]
    elif tag == 7:
        value = [reader.num("i"), reader.num("i")]
    elif tag == 8:
        value = [reader.num("i") for _ in range(count(reader, "B"))]
    elif tag in (10, 15, 20):
        value = reader.num("B")
    elif tag == 11:
        value = reader.num("d")
    elif tag == 13:
        value = reader.num("h")
    elif tag == 23:
        value = reader.num("H")
    elif tag == 14:
        value = reader.raw(count(reader)).hex()
    elif tag == 16:
        value = [boolean(reader) for _ in range(count(reader))]
    elif tag == 18:
        value = [[reader.num("f"), reader.num("f")] for _ in range(count(reader, "h"))]
    elif tag == 19:
        value = [reader.num("f"), reader.num("f")]
    elif tag == 22:
        value = [object_value(reader) for _ in range(count(reader))]
    else:
        raise ValueError(f"unsupported TypeIO object tag {tag}")
    return {"tag": tag, "value": value}


def controller_fields(reader):
    start = reader.pos
    tag = reader.num("B")
    result = {"serialized_tag": tag}
    if tag in (0, 1, 3):
        result["reference_id_or_position"] = reader.num("i")
    elif tag in (2, 5):
        result["wire_kind"] = "generic_factory" if tag == 2 else "assembler_factory"
    elif tag in (4, 6, 7, 8, 9):
        result["wire_kind"] = "command"
        attack, position = boolean(reader), boolean(reader)
        if position:
            result["target_position"] = [reader.num("f"), reader.num("f")]
        if attack:
            result["attack_target"] = {"kind": reader.num("B"), "id_or_position": reader.num("i")}
        if tag >= 6:
            result["command"] = reader.num("b")
        if tag >= 7:
            queue = []
            for _ in range(count(reader, "B")):
                kind = reader.num("B")
                if kind in (0, 1):
                    value = reader.num("i")
                elif kind == 2:
                    value = [reader.num("f"), reader.num("f")]
                else:
                    raise ValueError(f"invalid command queue kind {kind}")
                queue.append({"kind": kind, "value": value})
            result["queue"] = queue
        if tag == 8:
            result["stance"] = reader.num("B")
        if tag == 9:
            result["stances"] = [reader.num("B") for _ in range(count(reader, "B"))]
    else:
        raise ValueError(f"unsupported controller tag {tag}")
    result["serialized_bytes"] = reader.pos - start
    result["concrete_builder_state_serialized"] = False
    return result


def payload_unit_fields(chunk, content, saved_class=5):
    """Extract schema-anchored class 5/rev 7 prefix and fixed final 20 bytes.

    Payload/plan/status bodies between these sections are explicitly not decoded.
    Their variable length does not affect the fixed Team/Type/Vel/X/Y suffix.
    This avoids inventing a skip length for unframed nested building payloads.
    """
    reader = Reader(chunk)
    entity_class, entity_id, revision = reader.num("B"), reader.num("i"), reader.num("h")
    if (entity_class, revision) != (saved_class, 7):
        raise ValueError(f"expected mapped 115s Payload class {saved_class}/rev 7, got {entity_class}/{revision}")
    abilities = [reader.num("f") for _ in range(count(reader, "B"))]
    controller = controller_fields(reader)
    prefix = {
        "abilities_data": abilities,
        "controller": controller,
        "elevation": reader.num("f"),
        "flag": reader.num("d"),
        "health": reader.num("f"),
        "is_shooting": boolean(reader),
        "mine_tile": reader.num("i"),
    }
    mounts = []
    for _ in range(count(reader, "B")):
        mounts.append({"flags": reader.num("B"), "aim_x": reader.num("f"), "aim_y": reader.num("f")})
    prefix["mounts"] = mounts
    prefix["carried_payload_count"] = count(reader)
    suffix_start = len(chunk) - 20
    if reader.pos > suffix_start:
        raise ValueError("Payload unit prefix overlaps fixed class 5/rev 7 suffix")
    tail = Reader(chunk[suffix_start:])
    team, saved_unit_id = tail.num("B"), tail.num("h")
    return {
        "entity_class": 5,
        "saved_entity_class": entity_class,
        "entity_id": entity_id,
        "revision": revision,
        **prefix,
        "team": team,
        "saved_unit_type_id": saved_unit_id,
        "unit_type": content_name(content, 6, saved_unit_id),
        "update_building": boolean(tail),
        "velocity": [tail.num("f"), tail.num("f")],
        "position": [tail.num("f"), tail.num("f")],
        "chunk_bytes": len(chunk),
        "decoded_prefix_bytes": reader.pos,
        "decoded_suffix_bytes": 20,
        "unparsed_payload_plan_rotation_shield_spawn_stack_status_bytes": suffix_start - reader.pos,
        "world_entity_not_contained_payload": True,
    }


def entity_region(data, content):
    reader = Reader(data)
    mapping = {}
    for _ in range(count(reader, "h")):
        key = reader.num("h")
        mapping[key] = reader.utf()[0]
    if 5 in mapping and mapping[5] not in PAYLOAD_CLASS_NAMES:
        raise ValueError(f"saved class 5 maps to {mapping[5]!r}, outside the fixed Payload schema")
    teams = []
    for _ in range(count(reader)):
        team = reader.num("i")
        plans = []
        for _ in range(count(reader)):
            plans.append({
                "x": reader.num("h"), "y": reader.num("h"),
                "rotation": reader.num("h"), "saved_block_id": reader.num("h"),
                "config": object_value(reader),
            })
        teams.append({"team": team, "reconstruction_plans": plans})
    framed = []
    payload_units = []
    for _ in range(count(reader)):
        size = count(reader)
        offset = reader.pos
        chunk = reader.raw(size)
        header = Reader(chunk)
        entity_class, entity_id = header.num("B"), header.num("i")
        framed.append({"class": entity_class, "entity_id": entity_id, "offset": offset, "bytes": size})
        mapped_name = mapping.get(entity_class)
        if mapped_name in PAYLOAD_CLASS_NAMES or (mapped_name is None and entity_class == 5):
            unit = payload_unit_fields(chunk, content, entity_class)
            unit["offset_in_entities_region"] = offset
            payload_units.append(unit)
    if reader.pos != len(data):
        raise ValueError("entities region contains bytes after its declared entity chunks")
    return {
        "mapping": mapping,
        "team_reconstruction_plans": teams,
        "framed_entity_count": len(framed),
        "framed_entities": framed,
        "region_bytes": len(data),
        "framing_consumed_bytes": reader.pos,
        "payload_class_units": payload_units,
        "released_evoke_units": [unit for unit in payload_units if unit["unit_type"] == "evoke"],
        "field_decode_scope": "Class 5/rev 7 prefix through payload count and fixed 20-byte suffix only; other classes framed, not field-decoded.",
    }


def read_builder_save(path):
    """Read a real save, reusing the existing complete grid/chunk index reader."""
    grid = GRID["read_save"](path)
    raw = zlib.decompress(Path(path).read_bytes())

    def region(name):
        item = grid["regions"][name]
        return raw[item["offset"]:item["offset"] + item["bytes"]]

    header = Reader(region("content"))
    content = {}
    for _ in range(header.num("B")):
        kind = header.num("B")
        content[kind] = [header.utf()[0] for _ in range(count(header, "h"))]
    sources = []
    for index, (block, record) in enumerate(zip(grid["block_grid"], grid["tile_records"])):
        if block != "payload-source" or not record["has_main_building_chunk"]:
            continue
        offset, size = record["building_chunk_offset"], record["building_chunk_bytes"]
        chunk = raw[offset:offset + size]
        if size < 37:
            raise ValueError("PayloadSource chunk is shorter than its base, empty payload and configuration")
        if record["building_revision"] != 1:
            raise ValueError("PayloadSource configuration extraction requires frozen revision 1")
        base = Reader(chunk)
        revision, health = base.num("b"), base.num("f")
        rotation, team, base_revision = base.num("B"), base.num("B"), base.num("B")
        enabled, module_bits = boolean(base), base.num("B")
        if revision != 1 or rotation & 0x80 == 0 or base_revision not in (3, 4):
            raise ValueError("PayloadSource building base does not match frozen 115s writer")
        config = Reader(chunk[-12:])
        unit_id, block_id = config.num("h"), config.num("h")
        command_x, command_y = config.num("f"), config.num("f")
        sources.append({
            **GRID["tile_at"](grid, index % grid["width"], index // grid["width"]),
            "health": health,
            "rotation": rotation & 0x7F,
            "team": team,
            "base_revision": base_revision,
            "enabled": enabled,
            "module_bits": module_bits,
            "configured_saved_unit_id": unit_id,
            "configured_unit": None if unit_id == -1 else content_name(content, 6, unit_id),
            "configured_saved_block_id": block_id,
            "configured_block": None if block_id == -1 else content_name(content, 1, block_id),
            "configuration_cleared": unit_id == -1 and block_id == -1,
            "command_position": None if math.isnan(command_x) or math.isnan(command_y) else [command_x, command_y],
            "configuration_offset_in_decompressed_file": offset + size - 12,
            "configuration_bytes": 12,
            "decode_scope": "Building base prefix and exact revision 1 trailing configuration; held payload body not decoded.",
        })
    return {
        "file": grid["file"], "sha256": grid["sha256"], "version": grid["version"],
        "dimensions": [grid["width"], grid["height"]],
        "floor_overlay_sha256": grid["floor_overlay_sha256"],
        "floor_overlay_block_sha256": grid["floor_overlay_block_sha256"],
        "regions": grid["regions"],
        "payload_sources": sources,
        "entities": entity_region(region("entities"), content),
        "source_facts_not_runtime_observation": SOURCE_FACTS,
        "controller_evidence_boundary": "Serialized tag 2 proves only generic factory encoding, not a concrete BuilderAI instance or its internal state. Evoke's Builder(true,500,false) factory is established separately by frozen source. Runtime movement/flee/build behavior requires the real scene evidence.",
    }


def compare_builder_saves(emitted_path, after_path, client_path, source_coordinate=None):
    """Check emitted source configuration and stop-production/released-unit saves."""
    saves = {"server_emitted": read_builder_save(emitted_path),
             "server_after": read_builder_save(after_path),
             "client": read_builder_save(client_path)}
    configured = [source for source in saves["server_emitted"]["payload_sources"]
                  if source["configured_unit"] == "evoke" and source["configured_block"] is None]
    if source_coordinate is not None:
        configured = [source for source in configured if (source["x"], source["y"]) == tuple(source_coordinate)]
    coordinates = [(source["x"], source["y"]) for source in configured]
    checks = {"emitted_has_configured_evoke_source": bool(coordinates)}
    for name, save in saves.items():
        evokes = save["entities"]["released_evoke_units"]
        checks[name + "_has_released_evoke_world_entity"] = bool(evokes)
        checks[name + "_evoke_controllers_are_generic_factory_tag2"] = bool(evokes) and all(
            unit["controller"]["serialized_tag"] == 2 for unit in evokes)
        if name != "server_emitted":
            by_position = {(source["x"], source["y"]): source for source in save["payload_sources"]}
            checks[name + "_same_sources_configuration_cleared"] = bool(coordinates) and all(
                coordinate in by_position and by_position[coordinate]["configuration_cleared"] for coordinate in coordinates)
    failed = [name for name, passed in checks.items() if not passed]
    return {
        "ok": not failed,
        "checks": checks,
        "failed_checks": failed,
        "source_coordinates": coordinates,
        "saves": saves,
        "runtime_builder_behavior_proven_by_this_reader": False,
        "scope": "Actual source configuration and released Evoke entity fields only; original Duo/full-grid comparison remains a separate reader result.",
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("emitted", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("client", type=Path)
    parser.add_argument("--source", type=int, nargs=2, metavar=("X", "Y"))
    args = parser.parse_args()
    result = compare_builder_saves(args.emitted, args.after, args.client, args.source)
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return 0 if result["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
