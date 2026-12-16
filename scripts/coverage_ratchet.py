"""Compare complete, tracked-source lcov reports from two measured Git trees."""

import argparse
from dataclasses import dataclass
from pathlib import Path
import re
import subprocess
import sys


class CoverageError(ValueError):
    """Coverage could not be safely evaluated."""


@dataclass(frozen=True)
class Lines:
    covered: int
    executable: int
    uncovered_hints: tuple[int, ...]

    def __str__(self):
        return f"{self.covered}/{self.executable}"

    def regresses_from(self, base):
        return self.covered * base.executable < base.covered * self.executable


DECLARATION_FILES = frozenset({
    "src/states.rs", "src/player/components.rs", "src/npc/components.rs",
})


def declarations_without_code(tree, tracked):
    for path in sorted(DECLARATION_FILES & tracked):
        text = (tree / path).read_text(encoding="utf-8")
        # Deliberately conservative: new macro calls, modules, functions, or impls
        # must produce real line data rather than inherit declaration-only status.
        source = re.sub(r"/\*.*?\*/|//[^\n]*", "", text, flags=re.S)
        if not re.search(r"\b(fn|impl|macro|mod|extern|trait|unsafe)\b|!", source):
            yield path


def parse_report(text, root, tracked, declaration_only=()):
    root = root.resolve()
    reports = {}
    current = None
    record = {}
    summary = {}
    for line in text.splitlines():
        if line.startswith("SF:"):
            path = (root / line[3:]).resolve()
            current = path.relative_to(root).as_posix() if path.is_relative_to(root) else None
            record = {}
            summary = {}
        elif current not in tracked:
            continue
        elif line.startswith("DA:"):
            number, count, *_ = line[3:].split(",")
            number, count = int(number), int(count)
            if number < 1 or count < 0 or number in record:
                raise CoverageError(f"{current}: invalid or duplicate line record")
            record[number] = count
        elif line.startswith(("LF:", "LH:")):
            summary[line[:2]] = int(line[3:])
        elif line == "end_of_record":
            executable = summary.get("LF", 0)
            covered = summary.get("LH", -1)
            known_misses = tuple(sorted(number for number, count in record.items() if not count))
            # LLVM's file summary includes some lines omitted by LCOV's DA records
            # (notably macro-expansion and generic-instantiation locations).
            if not record or not 0 <= covered <= executable or not executable:
                raise CoverageError(f"{current}: missing or invalid executable line counts")
            if len(record) - len(known_misses) > covered or len(known_misses) > executable - covered:
                raise CoverageError(f"{current}: inconsistent executable line counts")
            if current in reports:
                raise CoverageError(f"{current}: duplicate source report")
            reports[current] = Lines(covered, executable, known_misses)
            current = None
    missing = tracked - reports.keys() - set(declaration_only)
    if missing:
        raise CoverageError("missing tracked Rust source data: " + ", ".join(sorted(missing)))
    return reports


def compare(base, candidate, renames):
    output = []
    failures = 0
    retained = set()
    for name, after in sorted(candidate.items()):
        old_name = renames.get(name, name)
        previous = base.get(old_name)
        if previous is None:
            status = "new baseline"
            prior = "new"
        else:
            retained.add(old_name)
            prior = str(previous)
            if after.regresses_from(previous):
                status = "REGRESSION"
                failures += 1
            else:
                status = "ok"
            if old_name != name:
                status += f"; renamed from {old_name}"
        missing = after.uncovered_hints
        shown = ", ".join(map(str, missing[:20]))
        unexpected = after.executable - after.covered - len(missing)
        remainder = f" (+{len(missing)-20} more line numbers)" if len(missing) > 20 else ""
        suffix = f"; uncovered lines: {shown}{remainder}" if missing else ""
        if unexpected:
            suffix += f"; {unexpected} uncovered in LLVM summary without LCOV locations"
        output.append(f"{name}: {prior} -> {after} ({status}){suffix}")
    for deleted in sorted(base.keys() - retained):
        output.append(f"{deleted}: {base[deleted]} -> deleted (not comparable)")
    return failures, output


def git(tree, *args):
    return subprocess.check_output(["git", "-C", str(tree), *args], text=True)


def tracked_rust(tree):
    files = set(git(tree, "ls-files", "-z", "--", "*.rs").rstrip("\0").split("\0"))
    if not files or files == {""}:
        raise CoverageError(f"{tree}: no tracked Rust source")
    # The optional Steam-only module is not part of either default native binary.
    return files - {"src/steam.rs"}


def renamed_rust(tree, base, candidate):
    fields = iter(git(tree, "diff", "--name-status", "-z", "-M", base, candidate).rstrip("\0").split("\0"))
    renames = {}
    for status in fields:
        if not status:
            break
        old = next(fields)
        if status.startswith(("R", "C")):
            new = next(fields)
            if status.startswith("R"):
                renames[new] = old
    return renames


def assert_merge_parents(tree, merge, base, head):
    if git(tree, "rev-parse", "HEAD").strip() != merge:
        raise CoverageError("checkout is not the exact proposed merge SHA")
    if git(tree, "rev-list", "--parents", "-n", "1", merge).split() != [merge, base, head]:
        raise CoverageError("proposal is not a merge of the exact target SHA and PR head")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    parents = commands.add_parser("parents")
    parents.add_argument("tree", type=Path)
    parents.add_argument("merge")
    parents.add_argument("base")
    parents.add_argument("head")
    check = commands.add_parser("compare")
    for side in ("base", "candidate"):
        check.add_argument(f"{side}_tree", type=Path)
        check.add_argument(f"{side}_report", type=Path)
    args = parser.parse_args()
    try:
        if args.command == "parents":
            assert_merge_parents(args.tree, args.merge, args.base, args.head)
            return 0
        base_files = tracked_rust(args.base_tree)
        candidate_files = tracked_rust(args.candidate_tree)
        base = parse_report(args.base_report.read_text(), args.base_tree, base_files,
                            declarations_without_code(args.base_tree, base_files))
        candidate = parse_report(args.candidate_report.read_text(), args.candidate_tree, candidate_files,
                                 declarations_without_code(args.candidate_tree, candidate_files))
        base_sha = git(args.base_tree, "rev-parse", "HEAD").strip()
        candidate_sha = git(args.candidate_tree, "rev-parse", "HEAD").strip()
        renames = renamed_rust(args.candidate_tree, base_sha, candidate_sha)
        declaration_only = candidate_files - candidate.keys()
        lost = {p for p in declaration_only if renames.get(p, p) in base}
        if lost:
            raise CoverageError("previously measured file lost line data: " + ", ".join(sorted(lost)))
        for path in sorted(declaration_only):
            print(f"{path}: declarations/constants only; no executable line data")
        failures, rows = compare(base, candidate, renames)
        print("Scope: default native executable; optional src/steam.rs is compile/lint checked separately.")
        print(f"Coverage (covered/executable lines): {base_sha} -> {candidate_sha}")
        print("\n".join(rows))
        if failures:
            print(f"Found {failures} per-file coverage regression(s).", file=sys.stderr)
        return int(failures > 0)
    except (OSError, subprocess.CalledProcessError, ValueError, StopIteration) as err:
        print(f"Coverage gate: {err}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
