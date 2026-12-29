import importlib.util
from pathlib import Path
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / 'check-rust-boundaries.py'
SPEC = importlib.util.spec_from_file_location('check_rust_boundaries', SCRIPT)
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)


class RustBoundaryTests(unittest.TestCase):
    def test_target_and_renamed_dependencies_cannot_bypass_the_boundary(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            path = root / 'crates' / 'one' / 'Cargo.toml'
            path.parent.mkdir(parents=True)
            path.write_text('[package]\nname="kutilities-one"\n[dependencies]\nkutilities-core="1"\n[target.\'cfg(windows)\'.dependencies]\nother={package="kutilities-two",version="1"}\n', encoding='utf-8')
            self.assertEqual(CHECK.check(root), ['kutilities-one -> kutilities-two'])


if __name__ == '__main__':
    unittest.main()
