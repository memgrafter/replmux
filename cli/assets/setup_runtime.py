"""Explicit provisioning for the default worker; never starts a service."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

PYZMQ_VERSION = "27.1.0"


def check_python(python, worker):
    subprocess.run(
        [str(python), "-c",
         "import sys, zmq; assert zmq.zmq_version(); compile(sys.argv[1], '<worker>', 'exec')",
         worker],
        check=True, timeout=30,
    )


def setup(root, worker, recreate=False):
    root = Path(root).expanduser().resolve()
    root.mkdir(parents=True, exist_ok=True)
    lock = root / "setup.lock"
    try:
        lock.mkdir()
    except FileExistsError:
        raise RuntimeError(f"Setup is locked: {lock}. Check for another setup process before removing it.")
    try:
        marker = root / "default-python"
        if marker.exists() and not recreate:
            python = Path(marker.read_text().strip())
            # Do not change an environment that existing kernels might be using.
            check_python(python, worker)
        else:
            environments = root / "environments"
            environments.mkdir(exist_ok=True)
            environment = Path(tempfile.mkdtemp(prefix="python-", dir=environments))
            # Keep the final path: moving a venv breaks installed script shebangs.
            subprocess.run([sys.executable, "-m", "venv", str(environment)], check=True, timeout=120)
            python = environment / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
            subprocess.run(
                [str(python), "-m", "pip", "install", "--disable-pip-version-check",
                 "--only-binary=:all:", f"pyzmq=={PYZMQ_VERSION}"],
                check=True, timeout=300,
            )
            check_python(python, worker)
        destination = root / "python_minimal_kernel.py"
        pending_worker = root / "python_minimal_kernel.py.pending"
        pending_worker.write_text(worker)
        pending_worker.replace(destination)
        if not marker.exists() or recreate:
            pending = root / "default-python.pending"
            pending.write_text(str(python) + "\n")
            pending.replace(marker)
        print(f"Default worker Python: {python}")
        print("No broker or system service was installed or started.")
    finally:
        lock.rmdir()


if __name__ == "__main__":
    try:
        setup(sys.argv[1], sys.argv[2], sys.argv[3:] == ["--recreate"])
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        sys.exit(f"Runtime setup failed: {error}. Existing environments were left unchanged.")
