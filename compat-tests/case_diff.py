#!/usr/bin/env python3
"""Case-by-case diff of two probe outputs, normalizing tokens/header-case/dates."""
import re
import sys

def norm(text):
    text = re.sub(r'"token":"[A-Za-z0-9_-]{43}"', '"token":"TOKEN"', text)
    lines = []
    for line in text.splitlines():
        if re.match(r'^date: ', line, re.I) or re.match(r'^Date: ', line):
            continue
        # lowercase header names
        m = re.match(r'^([A-Za-z][A-Za-z0-9-]*):(.*)$', line)
        if m and m.group(1).lower() in {'content-length','content-type','vary','allow',
                                        'access-control-allow-methods','access-control-allow-origin',
                                        'access-control-allow-headers','access-control-expose-headers',
                                        'access-control-max-age','connection'}:
            line = m.group(1).lower() + ':' + m.group(2)
        lines.append(line)
    return "\n".join(lines)

def split_cases(path):
    text = open(path).read()
    parts = re.split(r'^(=== CASE: .*|=== DBSTATE|=== SQL: .*)$', text, flags=re.M)
    cases = {}
    order = []
    # parts[0] is preamble; then name, body, name, body...
    for i in range(1, len(parts), 2):
        name = parts[i].strip()
        body = norm(parts[i + 1]).strip()
        cases[name] = body
        order.append(name)
    return cases, order

go, go_order = split_cases(sys.argv[1])
rust, rust_order = split_cases(sys.argv[2])

mismatches = 0
for name in go_order:
    if name not in rust:
        print(f"MISSING IN RUST: {name}")
        mismatches += 1
        continue
    if go[name] != rust[name]:
        mismatches += 1
        print(f"=== MISMATCH: {name}")
        g = go[name].splitlines()
        r = rust[name].splitlines()
        for i in range(max(len(g), len(r))):
            gl = g[i] if i < len(g) else "<none>"
            rl = r[i] if i < len(r) else "<none>"
            if gl != rl:
                print(f"  GO:   {gl}")
                print(f"  RUST: {rl}")
print(f"\nTOTAL MISMATCHED CASES: {mismatches} / {len(go_order)}")
