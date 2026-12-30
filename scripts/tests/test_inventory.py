import importlib.util
import json
from pathlib import Path
import tempfile
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / 'check-third-party-inventory.py'
SPEC = importlib.util.spec_from_file_location('check_inventory', SCRIPT)
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)


class InventoryTests(unittest.TestCase):
    def test_missing_and_stale_packages_are_reported(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'apps/desktop').mkdir(parents=True)
            (root / 'Cargo.lock').write_text('[[package]]\nname="rust-one"\nversion="1.0"\nsource="registry+test"\n', encoding='utf-8')
            (root / 'apps/desktop/package-lock.json').write_text(json.dumps({'packages': {'node_modules/js-one': {'version': '2.0'}}}), encoding='utf-8')
            (root / 'THIRD_PARTY_DEPENDENCIES.md').write_text(
                '## Rust / Cargo\n| rust-old | 1.0 | MIT | https://example.org/ |\n'
                '## JavaScript / npm\n| js-one | 2.0 | see upstream | https://example.org/ |\n', encoding='utf-8')
            issues, unknown = CHECK.check(root)
            self.assertEqual(unknown, 1)
            self.assertTrue(any('missing rust-one 1.0' in issue for issue in issues))
            self.assertTrue(any('no longer locked rust-old 1.0' in issue for issue in issues))

    def test_duplicate_rows_are_rejected(self):
        row = '| package | 1.0 | MIT | https://example.org/ |\n'
        with self.assertRaises(ValueError):
            CHECK.inventory('## Rust / Cargo\n' + row + row)

    def test_cargo_tree_handles_colored_duplicate_markers_and_names(self):
        output = (
            "one v1.0 | MIT OR Apache-2.0\n"
            "one v1.0 | MIT OR Apache-2.0 \x1b[33m\x1b[2m(*)\x1b[39m\x1b[22m\n"
            "\x1b[32mtwo\x1b[0m v2.0 (proc-macro) | Apache-2.0\n"
        )
        self.assertEqual(CHECK.parse_cargo_tree(output), {
            ('one', '1.0'): 'MIT OR Apache-2.0',
            ('two', '2.0'): 'Apache-2.0',
        })

    def test_colored_cargo_output_keeps_real_license_mismatches(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'THIRD_PARTY_DEPENDENCIES.md').write_text(
                '## Rust / Cargo\n| one | 1.0 | MIT | https://example.org/ |\n', encoding='utf-8')
            issues = CHECK.check_windows_graph(root, 'one v1.0 | Apache-2.0 \x1b[33m(*)\x1b[0m\n')
            self.assertEqual(issues, ['Windows graph: license metadata differs for one 1.0'])

    def test_windows_graph_flags_unknown_and_mismatched_licenses(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'THIRD_PARTY_DEPENDENCIES.md').write_text(
                '## Rust / Cargo\n| one | 1.0 | MIT | https://example.org/ |\n'
                '| two | 2.0 | see upstream | https://example.org/ |\n', encoding='utf-8')
            issues = CHECK.check_windows_graph(root, 'one v1.0 | Apache-2.0\ntwo v2.0 | MIT\n')
            self.assertEqual(len(issues), 2)
            self.assertTrue(any('differs for one' in item for item in issues))
            self.assertTrue(any('missing license metadata for two' in item for item in issues))


if __name__ == '__main__':
    unittest.main()
