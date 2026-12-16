from pathlib import Path
import subprocess
import tempfile
import unittest

from coverage_ratchet import CoverageError, Lines, assert_merge_parents, compare, declarations_without_code, parse_report, renamed_rust, tracked_rust


def lines(covered, total):
    return Lines(covered, total, tuple(range(covered + 1, total + 1)))


class RatchetTest(unittest.TestCase):
    def test_file_regression_fails_despite_total_gain(self):
        before = {"a.rs": lines(4, 5), "b.rs": lines(1, 10)}
        after = {"a.rs": lines(3, 5), "b.rs": lines(10, 10)}
        failures, rows = compare(before, after, {})
        self.assertEqual(failures, 1)
        self.assertIn("REGRESSION", rows[0])
        self.assertIn("uncovered lines: 4, 5", rows[0])

    def test_improvement_is_next_baseline(self):
        first = {"src/main.rs": lines(2, 4)}
        improved = {"src/main.rs": lines(3, 4)}
        self.assertEqual(compare(first, improved, {})[0], 0)
        self.assertEqual(compare(improved, first, {})[0], 1)

    def test_exact_ratio_and_full_coverage(self):
        self.assertEqual(compare({"x": lines(1, 3)}, {"x": lines(2, 6)}, {})[0], 0)
        self.assertEqual(compare({"x": lines(9_999, 10_000)}, {"x": lines(9_998, 10_000)}, {})[0], 1)
        self.assertEqual(compare({"x": lines(1, 1)}, {"x": lines(99, 100)}, {})[0], 1)

    def test_new_deleted_and_renamed(self):
        before = {"old.rs": lines(2, 2), "deleted.rs": lines(1, 2)}
        after = {"renamed.rs": lines(2, 3), "new.rs": lines(0, 3)}
        failures, rows = compare(before, after, {"renamed.rs": "old.rs"})
        self.assertEqual(failures, 1)
        self.assertIn("new baseline", rows[0])
        self.assertIn("renamed from old.rs", rows[1])
        self.assertIn("deleted (not comparable)", rows[2])

    def test_lcov_ignores_other_checkout_and_requires_all_tracked_files(self):
        root = Path("/tmp/coverage-example/candidate")
        source = "SF:src/main.rs\nDA:7,1\nDA:8,0\nLF:2\nLH:1\nend_of_record\n"
        other = "SF:../base/src/main.rs\nDA:7,0\nLF:1\nLH:0\nend_of_record\n"
        self.assertEqual(parse_report(other + source, root, {"src/main.rs"})["src/main.rs"].uncovered_hints, (8,))
        for report, expected in (
            (other, {"src/main.rs"}),
            (source, {"src/main.rs", "src/extra.rs"}),
            (source + source, {"src/main.rs"}),
            (source.replace("LF:2", "LF:1"), {"src/main.rs"}),
            ("SF:src/main.rs\nLF:0\nLH:0\nend_of_record\n", {"src/main.rs"}),
            (source.removesuffix("end_of_record\n"), {"src/main.rs"}),
        ):
            with self.assertRaises(CoverageError):
                parse_report(report, root, expected)

    def test_llvm_summary_authoritative_when_da_locations_are_incomplete(self):
        text = "SF:src/main.rs\nDA:1,2\nDA:3,0\nLF:4\nLH:2\nend_of_record\n"
        report = parse_report(text, Path("/tmp/coverage-example"), {"src/main.rs"})
        self.assertEqual(report["src/main.rs"], Lines(2, 4, (3,)))
        self.assertIn("1 uncovered in LLVM summary without LCOV locations", compare(report, report, {})[1][0])

    def test_only_existing_declarations_can_lack_executable_data(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            root.joinpath("src").mkdir()
            state = root / "src/states.rs"
            state.write_text("// No runtime fn shown here.\n pub enum State { Menu }\n")
            valid = set(declarations_without_code(root, {"src/states.rs", "src/other.rs"}))
            self.assertEqual(valid, {"src/states.rs"})
            self.assertEqual(parse_report("", root, valid, valid), {})
            state.write_text("pub fn f() {}")
            self.assertEqual(list(declarations_without_code(root, valid)), [])
            with self.assertRaises(CoverageError):
                parse_report("", root, valid, declarations_without_code(root, valid))

    def test_steam_is_the_only_out_of_scope_module(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            subprocess.run(["git", "init", "-q", folder], check=True)
            (root / "src").mkdir()
            for name in ("steam.rs", "steam_helpers.rs", "main.rs"):
                (root / "src" / name).touch()
            subprocess.run(["git", "-C", folder, "add", "."], check=True)
            self.assertEqual(tracked_rust(root), {"src/main.rs", "src/steam_helpers.rs"})

    def test_merge_parents_and_git_rename(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            def git(*args):
                return subprocess.check_output(
                    ["git", "-C", folder, "-c", "user.name=Test", "-c", "user.email=test@example.invalid", *args],
                    text=True,
                    stderr=subprocess.DEVNULL,
                ).strip()

            git("init", "-q", "-b", "main")
            (root / "before.rs").write_text("fn sample() {}\n")
            git("add", ".")
            git("commit", "-qm", "start")
            git("checkout", "-qb", "feature")
            git("mv", "before.rs", "after.rs")
            git("commit", "-qm", "rename")
            head = git("rev-parse", "HEAD")
            git("checkout", "-q", "main")
            git("commit", "--allow-empty", "-qm", "exact new target")
            base = git("rev-parse", "HEAD")
            git("merge", "--no-ff", "-qm", "merge", head)
            merge = git("rev-parse", "HEAD")
            assert_merge_parents(root, merge, base, head)
            with self.assertRaises(CoverageError):
                assert_merge_parents(root, merge, head, base)
            with self.assertRaises(CoverageError):
                assert_merge_parents(root, head, base, head)
            self.assertEqual(renamed_rust(root, base, merge), {"after.rs": "before.rs"})


if __name__ == "__main__":
    unittest.main()
