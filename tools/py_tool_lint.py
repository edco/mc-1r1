#!/usr/bin/env python3
"""Zero-dependency static AST linter for `mc-1r1/tools/**/*.py`.

Catches the silent bug classes uncovered in PROCESS-REVIEW-1.md:
  1. Syntax errors
  2. Tautological self-comparisons (`x == x`, `x != x`, `a[i] != a[i]`, etc. —
     the `gen_probe_macph.py:379` `regs[i][0] != regs[i][0]` bug class).
     Annotate genuine NaN checks with `# noqa: self-cmp`.
  3. Duplicate constant keys in dict literals.

Usage:
    python3 tools/py_tool_lint.py
"""
import ast
import glob
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def check_file(path):
    src = open(path).read()
    lines = src.splitlines()
    issues = []
    try:
        tree = ast.parse(src, filename=path)
    except SyntaxError as exc:
        return [f"{path}:{exc.lineno}: SyntaxError: {exc.msg}"]

    for node in ast.walk(tree):
        if isinstance(node, ast.Compare) and len(node.ops) == 1 and len(node.comparators) == 1:
            op = node.ops[0]
            if isinstance(op, (ast.Eq, ast.NotEq, ast.Lt, ast.LtE, ast.Gt, ast.GtE, ast.Is, ast.IsNot)):
                left_s = ast.dump(node.left)
                right_s = ast.dump(node.comparators[0])
                if left_s == right_s:
                    line_txt = lines[node.lineno - 1] if node.lineno - 1 < len(lines) else ""
                    if "noqa: self-cmp" not in line_txt:
                        issues.append(
                            f"{os.path.relpath(path, os.path.dirname(HERE))}:{node.lineno}: "
                            f"tautological self-comparison: {line_txt.strip()}"
                        )
        elif isinstance(node, ast.Dict):
            seen = set()
            for k in node.keys:
                if isinstance(k, ast.Constant):
                    key_repr = (type(k.value), k.value)
                    if key_repr in seen:
                        issues.append(
                            f"{os.path.relpath(path, os.path.dirname(HERE))}:{k.lineno}: "
                            f"duplicate dict key {k.value!r}"
                        )
                    seen.add(key_repr)
    return issues


def main():
    files = sorted(glob.glob(os.path.join(HERE, "**", "*.py"), recursive=True))
    issues = []
    for p in files:
        issues.extend(check_file(p))
    if issues:
        for i in issues:
            print("LINT FAIL:", i)
        return 1
    print(f"PY-TOOL LINT PASS ({len(files)} files)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
