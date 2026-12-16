#!/usr/bin/env python3
"""Shortlist native-upscaler shader candidates from VODKA diagnostics.

This is a binding-based heuristic, not shader identification or GPU timing.
It reads capture files only; no game files, GPU calls or external packages.
"""
import argparse
import collections
import json
import re
from pathlib import Path

OP = re.compile(r"^(\d+) list (0x[0-9a-f]+) (.*)$", re.I)
STAGE = re.compile(r"\|\s*([0-9a-f]{16}):", re.I)
# State::reads prints: "<hash> <kind> s<slot>+<entry>: <description>".
TABLE = re.compile(r'"([0-9a-f]{16})\s+(\w+)\s+s\d+\+\d+:\s*([^"]*)"', re.I)
SHAPE = re.compile(r"\b(\d+)x(\d+)\s+f(\d+)\b")
TARGETS = re.compile(r"\btargets (\[.*?\]) depth ", re.I)
ADDRESS = re.compile(r"\b(?:of|at)\s+(0x[0-9a-f]+)\b", re.I)


def size(text):
    match = re.fullmatch(r"([1-9]\d*)x([1-9]\d*)", text.lower())
    if not match:
        raise argparse.ArgumentTypeError("expected WIDTHxHEIGHT")
    return tuple(map(int, match.groups()))


def near(a, b, tolerance):
    return all(abs(x-y) <= tolerance for x, y in zip(a, b))


def bindings(body):
    """Read only explicitly named table resources; never infer bindless slots."""
    for match in TABLE.finditer(body):
        shader, kind, desc = match.groups()
        shape = SHAPE.search(desc)
        if shape and kind.lower() in ("srv", "uav"):
            addr = ADDRESS.search(desc)
            yield shader.lower(), kind.lower(), tuple(map(int, shape.groups()[:2])), int(shape[3]), addr[1] if addr else None
    # Pixel render targets are writes. Do not treat depth or viewports as color writes.
    targets = TARGETS.search(body)
    if targets:
        try:
            values = json.loads(targets[1])
        except ValueError:
            return
        for desc in values:
            shape = SHAPE.search(desc)
            if shape:
                for shader in STAGE.findall(body):
                    yield shader.lower(), "graphics_target", tuple(map(int, shape.groups()[:2])), int(shape[3]), desc.split()[0]


def scan(paths, output, render, tolerance=16):
    candidates = {}
    inventory = collections.Counter()
    op_count = 0
    for path in paths:
        with path.open(encoding="utf-8", errors="replace") as stream:
            for line in stream:
                match = OP.match(line.rstrip("\n"))
                if not match:
                    continue
                op_count += 1
                number, command_list, body = match.groups()
                groups = collections.defaultdict(list)
                for shader, kind, dims, fmt, addr in bindings(body):
                    groups[shader].append((kind, dims, fmt, addr))
                    inventory[(kind, dims, fmt)] += 1
                for shader, views in groups.items():
                    low = [v for v in views if v[0] == "srv" and near(v[1], render, tolerance)]
                    high = [v for v in views if v[0] != "srv" and near(v[1], output, tolerance)]
                    history = [v for v in views if v[0] == "srv" and near(v[1], output, tolerance)]
                    if not low or not high:
                        continue
                    item = candidates.setdefault(shader, {"shader": shader, "matches": 0, "output_sized_reads": 0, "examples": []})
                    item["matches"] += 1
                    item["output_sized_reads"] += bool(history)
                    if len(item["examples"]) < 8:
                        item["examples"].append({"file": str(path), "line": int(number), "list": command_list,
                                                  "render_reads": low, "output_writes": high, "output_reads": history})
    return {"operations": op_count, "output": output, "render": render, "tolerance": tolerance,
            "note": "Candidates only; an output-sized read is not proof of temporal history. Graphics targets are attributed to all listed stages. Recording order is not GPU execution order. Bindless resources may be missing.",
            "candidates": sorted(candidates.values(), key=lambda c: (-c["output_sized_reads"], -c["matches"], c["shader"])),
            "binding_inventory": [{"kind": k, "size": d, "format": f, "mentions": n}
                                  for (k, d, f), n in inventory.most_common()]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("capture", type=Path, help="directory containing frame-*-ops.txt")
    parser.add_argument("--output", required=True, type=size)
    parser.add_argument("--render", required=True, type=size)
    parser.add_argument("--tolerance", type=int, default=16)
    args = parser.parse_args()
    if not 0 <= args.tolerance <= 64:
        parser.error("tolerance must be 0..64 pixels")
    if all(abs(a-b) <= 2*args.tolerance for a,b in zip(args.output,args.render)):
        parser.error("render and output sizes must be distinguishable at this tolerance")
    paths = sorted(args.capture.glob("frame-*-ops.txt"))
    if not paths:
        parser.error("no frame-*-ops.txt files found")
    report = scan(paths, args.output, args.render, args.tolerance)
    if not report["operations"]:
        parser.error("no recognized operations in capture")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
