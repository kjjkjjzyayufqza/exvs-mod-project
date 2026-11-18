#!/usr/bin/env python3
"""Check a vernier model's table -> shell -> joints -> effect references.

Reads existing assets with exvs2-json; effect packs are metadata-only reads.
This proves asset references, not MSC controller startup or in-game behaviour.
"""
from __future__ import annotations

import argparse
import collections
import json
from pathlib import Path
import struct
import subprocess

from check_fhm2d_structure import read_archive


def validate(data: dict, model_id: int, shell_ids: list[int], joint_hashes: list[int],
             effect_ids: set[int] | None = None) -> dict:
    errors = []
    rows = data['entries']
    ids = [row['entryId'] for row in rows]
    if ids != sorted(set(ids)) or ids != data['entryIds']:
        errors.append({'code': 'ROW_ORDER', 'detail': 'entryIds and rows must agree in unsigned ascending order without duplicates'})
    if shell_ids.count(model_id) != 1:
        errors.append({'code': 'MODEL_BINDING', 'detail': f'shell must contain model {model_id:#010x} exactly once'})
    selected = [row for row in rows if row['hitgroupRef'] == model_id]
    if not selected:
        errors.append({'code': 'NO_MODEL_ROWS', 'detail': f'no rows bind model {model_id:#010x}'})
    joints = collections.Counter(joint_hashes)
    for row in selected:
        row_id = row['entryId']
        bone = row['boneHash']
        if joints[bone] != 1:
            errors.append({'code': 'BONE_BINDING', 'entryId': row_id,
                           'detail': f'joint hash {bone:#010x} is missing or ambiguous'})
        if effect_ids is not None:
            for field in ('effectId', 'effectModelHash'):
                value = row[field]
                if value and value not in effect_ids:
                    errors.append({'code': 'EFFECT_MISSING', 'entryId': row_id,
                                   'detail': f'{field} resource {value:#010x} is not registered in supplied packs'})
    return {'ok': not errors, 'modelId': f'{model_id:#010x}',
            'totalRows': len(rows), 'selectedRows': len(selected), 'errors': errors,
            'warnings': [] if effect_ids is not None else ['Effect resources were not checked; supply --effect-pack.'],
            'evidence': 'Static asset bindings only; verify MSC paired start/stop and test in game.'}


def inspect(executable: Path, path: Path, kind: str) -> dict:
    result = subprocess.run([str(executable), 'inspect', str(path), '--type', kind],
                            capture_output=True, text=True, encoding='utf-8', check=True)
    return json.loads(result.stdout)['data']


def shell_model_ids(path: Path) -> list[int]:
    raw = path.read_bytes()
    if len(raw) < 16:
        raise ValueError('incomplete shell header')
    magic, version, _, count = struct.unpack_from('<4sIII', raw)
    if magic != b'SHLL' or version != 100 or len(raw) != 16+count*32:
        raise ValueError('expected SHLL version 100 and exactly count * 32 record bytes')
    return [struct.unpack_from('<I', raw, 16+i*32)[0] for i in range(count)]


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('table', type=Path)
    parser.add_argument('--model-id', type=lambda value: int(value, 0), required=True)
    parser.add_argument('--shell', type=Path, required=True)
    parser.add_argument('--jnttbl', type=Path, required=True, help='joint table belonging to the selected shell model')
    parser.add_argument('--effect-pack', type=Path, action='append', default=[], help='currently loaded common/own effect archive; repeat as needed')
    parser.add_argument('--inspector', type=Path, default=Path(__file__).resolve().parents[1]/'src-tauri/target/debug/exvs2_json.exe')
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args(argv)
    try:
        if not 0 <= args.model_id <= 0xffffffff:
            raise ValueError('model ID must be an unsigned 32-bit integer')
        table = inspect(args.inspector, args.table, 'vernier-table')
        joint_data = inspect(args.inspector, args.jnttbl, 'jnttbl')
        joints = [bone['boneHash']['value'] & 0xffffffff for bone in joint_data['bones']]
        effects = None
        if args.effect_pack:
            effects = set()
            for path in args.effect_pack:
                entries, _ = read_archive(path)
                effects.update(row['unk3'] & 0xffffffff for row in entries if row['type'] == 'Item')
        report = validate(table, args.model_id, shell_model_ids(args.shell), joints, effects)
    except (OSError, ValueError, KeyError, TypeError, struct.error, subprocess.CalledProcessError) as error:
        report = {'ok': False, 'errors': [{'code': 'INPUT', 'detail': str(error)}]}
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        print(('PASS ' if report['ok'] else 'FAIL ')+str(args.table))
        print(json.dumps(report, ensure_ascii=False))
    return 0 if report['ok'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
