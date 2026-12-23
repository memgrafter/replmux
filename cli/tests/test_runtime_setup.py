"""Provisioning tests: no downloads, package installation, or live kernel changes."""
import importlib.util
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location(
    "setup_runtime", Path(__file__).parents[1] / "assets/setup_runtime.py"
)
runtime = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runtime)


class SetupTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def marker(self):
        return self.root / "default-python"

    @patch.object(runtime.subprocess, "run")
    def test_fresh_setup_publishes_after_dependency_check(self, run):
        def execute(args, **kwargs):
            self.assertTrue(kwargs["check"])
            self.assertGreater(kwargs["timeout"], 0)
            self.assertFalse(self.marker().exists())
        run.side_effect = execute
        runtime.setup(self.root, "worker")
        self.assertEqual(run.call_count, 3)
        self.assertIn("venv", run.call_args_list[0].args[0])
        self.assertIn(f"pyzmq=={runtime.PYZMQ_VERSION}", run.call_args_list[1].args[0])
        self.assertTrue(self.marker().read_text().startswith(str(self.root.resolve() / "environments")))
        self.assertEqual((self.root / "python_minimal_kernel.py").read_text(), "worker")
        self.assertFalse((self.root / "setup.lock").exists())

    @patch.object(runtime.subprocess, "run")
    def test_repeat_setup_only_checks_existing_environment(self, run):
        self.marker().write_text("/existing/python\n")
        runtime.setup(self.root, "worker")
        self.assertEqual(run.call_count, 1)
        self.assertEqual(self.marker().read_text(), "/existing/python\n")
        self.assertFalse((self.root / "environments").exists())

    @patch.object(runtime.subprocess, "run")
    def test_failed_recreation_preserves_old_default_and_worker(self, run):
        self.marker().write_text("/existing/python\n")
        (self.root / "python_minimal_kernel.py").write_text("old")
        run.side_effect = subprocess.CalledProcessError(1, "venv")
        with self.assertRaises(subprocess.CalledProcessError):
            runtime.setup(self.root, "new", recreate=True)
        self.assertEqual(self.marker().read_text(), "/existing/python\n")
        self.assertEqual((self.root / "python_minimal_kernel.py").read_text(), "old")
        self.assertFalse((self.root / "setup.lock").exists())

    @patch.object(runtime.subprocess, "run")
    def test_successful_recreation_selects_new_environment(self, run):
        self.marker().write_text("/existing/python\n")
        runtime.setup(self.root, "worker", recreate=True)
        self.assertNotEqual(self.marker().read_text(), "/existing/python\n")
        self.assertEqual(run.call_count, 3)

    @patch.object(runtime.subprocess, "run")
    def test_failed_dependency_install_does_not_publish(self, run):
        run.side_effect = [None, subprocess.CalledProcessError(1, "pip")]
        with self.assertRaises(subprocess.CalledProcessError):
            runtime.setup(self.root, "worker")
        self.assertFalse(self.marker().exists())
        self.assertFalse((self.root / "setup.lock").exists())

    @patch.object(runtime.subprocess, "run")
    def test_failed_worker_check_does_not_publish(self, run):
        run.side_effect = [None, None, subprocess.CalledProcessError(1, "check")]
        with self.assertRaises(subprocess.CalledProcessError):
            runtime.setup(self.root, "worker")
        self.assertFalse(self.marker().exists())
        self.assertFalse((self.root / "python_minimal_kernel.py").exists())
        self.assertFalse((self.root / "setup.lock").exists())

    @patch.object(runtime.subprocess, "run")
    def test_concurrent_setup_is_refused_without_touching_lock(self, run):
        (self.root / "setup.lock").mkdir()
        with self.assertRaisesRegex(RuntimeError, "locked"):
            runtime.setup(self.root, "worker")
        run.assert_not_called()
        self.assertTrue((self.root / "setup.lock").is_dir())

    @patch.object(runtime.subprocess, "run")
    def test_broken_existing_environment_requires_explicit_recreation(self, run):
        self.marker().write_text("/existing/python\n")
        run.side_effect = FileNotFoundError("missing Python")
        with self.assertRaises(FileNotFoundError):
            runtime.setup(self.root, "worker")
        self.assertEqual(self.marker().read_text(), "/existing/python\n")
        self.assertFalse((self.root / "environments").exists())


if __name__ == "__main__":
    unittest.main()
