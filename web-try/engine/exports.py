"""Takes names off the exports of a WebAssembly module: python3 -I exports.py <in> <out> <names to keep>...

Rust exports every C name of the module, also those only the database's C code calls. They take addresses and
believe them, so the page must not see them (SPEC-0390 behaviour 6a).
"""
import sys


def number(data, at):
    value = shift = 0
    while True:
        byte = data[at]
        value |= (byte & 127) << shift
        at, shift = at + 1, shift + 7
        if byte < 128:
            return value, at


def encoded(value):
    out = bytearray()
    while value > 127:
        out.append(value & 127 | 128)
        value >>= 7
    return bytes(out + bytes([value]))


source, target, *keep = sys.argv[1:]
module = open(source, "rb").read()
out, at, seen = bytearray(module[:8]), 8, set()
while at < len(module):
    kind, start = module[at], at
    size, at = number(module, at + 1)
    end = at + size
    if kind != 7:  # not the export section
        out += module[start:end]
    else:
        count, at = number(module, at)
        kept = []
        for _ in range(count):
            first = at
            length, at = number(module, at)
            name = module[at : at + length].decode()
            _, at = number(module, at + length + 1)
            if name in keep:
                kept.append(module[first:at])
                seen.add(name)
        body = encoded(len(kept)) + b"".join(kept)
        out += bytes([7]) + encoded(len(body)) + body
    at = end
if seen != set(keep):
    sys.exit(f"exports.py: not in the module: {sorted(set(keep) - seen)}")
open(target, "wb").write(out)
