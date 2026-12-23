"""Opt-in live setup check. Downloads a wheel into an isolated temporary HOME.

REPLMUX_TEST_BINARY=/absolute/path/replmux \
REPLMUX_TEST_BASE_PYTHON=/absolute/path/python3 \
python3 -m unittest discover -s cli/tests -p test_cli_setup_live.py -v
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import unittest


@unittest.skipUnless(os.environ.get("REPLMUX_TEST_BINARY"), "opt-in live setup test")
class LiveSetupTests(unittest.TestCase):
    def test_setup_and_transports(self):
        binary = str(Path(os.environ["REPLMUX_TEST_BINARY"]).resolve())
        base = os.environ.get("REPLMUX_TEST_BASE_PYTHON", "python3")
        with tempfile.TemporaryDirectory(prefix="rm-live-", dir="/tmp") as temporary:
            home = Path(temporary)
            environment = dict(os.environ, HOME=str(home), USERPROFILE=str(home))
            for key in tuple(environment):
                if key.startswith("REPLMUX_"):
                    del environment[key]
            broker = None
            socket = home / "broker.sock"

            def cli(*args, ok=True):
                result = subprocess.run(
                    [binary, "--broker-socket", str(socket), *args],
                    env=environment, cwd=home, capture_output=True, text=True, timeout=480,
                )
                self.assertEqual(result.returncode == 0, ok, result.stdout + result.stderr)
                return result

            try:
                help_text = cli("--help").stdout
                self.assertIn("setup", help_text)
                self.assertIn("\n  runtime ", help_text)
                runtime_help = cli("runtime", "--help").stdout
                self.assertIn("HTTP API", runtime_help)
                self.assertIn("does not launch kernels", runtime_help)
                metadata = cli("--api-url", "http://127.0.0.1:1", "runtime", "list", ok=False)
                self.assertIn("HTTP request failed", metadata.stderr)
                self.assertNotIn("deprecated", metadata.stderr)
                cli("setup", "--base-python", base)
                root = home / ".local/share/replmux"
                marker = root / "default-python"
                old_python = marker.read_text()
                self.assertTrue(Path(old_python.strip()).is_file())
                self.assertFalse(socket.exists())
                self.assertFalse((home / ".config/systemd").exists())
                cli("setup", "--base-python", base)
                self.assertEqual(marker.read_text(), old_python)
                cli("--transport", "auto", "kernel", "create", "probe")
                cli("--transport", "local", "kernel", "exec", "probe", "value = 41")
                response = cli("--json", "--transport", "local", "kernel", "exec", "probe", "value + 1")
                self.assertEqual(json.loads(response.stdout)["result"], "42")
                cli("setup", "--base-python", base, "--recreate")
                self.assertNotEqual(marker.read_text(), old_python)
                self.assertTrue(Path(old_python.strip()).is_file())
                self.assertIn("42", cli("kernel", "exec", "probe", "value + 1").stdout)
                broker = subprocess.Popen(
                    [binary, "--broker-socket", str(socket), "serve"],
                    env=environment, cwd=home, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                )
                for _ in range(50):
                    if socket.exists():
                        break
                    self.assertIsNone(broker.poll(), "broker exited before readiness")
                    time.sleep(0.1)
                self.assertTrue(socket.exists(), "broker readiness timed out")
                cli("--transport", "socket", "kernel", "exec", "probe", "value += 1")
                self.assertIn("42", cli("--transport", "auto", "kernel", "exec", "probe", "value").stdout)
                cli("--transport", "socket", "kernel", "create", "managed")
                self.assertIn("42", cli("--transport", "socket", "kernel", "exec", "managed", "6 * 7").stdout)
                marker.write_text(str(home / "missing-python"))
                failed = cli("--transport", "local", "kernel", "create", "broken", ok=False)
                self.assertIn("setup --recreate", failed.stderr)
                self.assertIn("probe", cli("--transport", "local", "kernel", "list").stdout)
                cli("--transport", "local", "--python", old_python.strip(), "kernel", "create", "override")
                cli("--transport", "local", "kernel", "delete", "override")
                cli("--transport", "local", "kernel", "delete", "probe")
                cli("--transport", "socket", "kernel", "delete", "managed")
            finally:
                for name in ("probe", "managed", "override", "broken"):
                    subprocess.run(
                        [binary, "--transport", "local", "kernel", "delete", name],
                        env=environment, cwd=home, capture_output=True, timeout=15,
                    )
                if broker is not None:
                    broker.terminate()
                    try:
                        broker.wait(timeout=10)
                    except subprocess.TimeoutExpired:
                        broker.kill()
                        broker.wait(timeout=5)


if __name__ == "__main__":
    unittest.main()
