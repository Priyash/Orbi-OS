#!/usr/bin/env python3
import importlib.util
import os
import subprocess
from pathlib import Path
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("orbi_native_supervisor", HERE / "native_supervisor.py")
mod = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = mod
spec.loader.exec_module(mod)

class FakeCgroup:
    def __init__(self, worker_id):
        self.path = Path(os.environ["ORBI_TEST_CGROUP_ROOT"]) / worker_id
        self.attached = []
        self.terminated = False
    def create(self, **kwargs):
        self.limits = kwargs
        self.path.mkdir()
    def attach(self, pid):
        (self.path / "attached_pid").write_text(str(pid))
    def terminate(self):
        (self.path / "terminated").write_text("yes")
        self.terminated = True

class NativeSupervisorTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        os.environ["ORBI_TEST_CGROUP_ROOT"] = str(self.root / "cgroups")
        (self.root / "cgroups").mkdir()
        self.cgroups = {}
        def factory(worker_id):
            item = FakeCgroup(worker_id)
            self.cgroups[worker_id] = item
            return item
        self.supervisor = mod.LinuxWorkerSupervisor(self.root / "state.db", factory)

    def tearDown(self):
        try:
            for worker_id, *_ in self.supervisor.snapshot():
                try:
                    self.supervisor.stop(worker_id, 0.1)
                except Exception:
                    pass
            self.supervisor.close()
        except Exception:
            pass
        self.tmp.cleanup()

    def test_clone3_launcher_compiles_and_fails_closed_for_non_cgroup_fd(self):
        source = HERE / "native" / "orbi-clone3-launcher.c"
        with tempfile.TemporaryDirectory() as build:
            binary = Path(build) / "orbi-clone3-launcher"
            subprocess.run(["gcc", "-O2", "-Wall", "-Wextra", "-Werror", str(source), "-o", str(binary)], check=True)
            sentinel = Path(build) / "must-not-exist"
            fd = os.open("/dev/null", os.O_RDONLY)
            try:
                result = subprocess.run([str(binary), "--cgroup-fd", str(fd), "--timeout-ms", "1000",
                    "--", "/usr/bin/touch", str(sentinel)], pass_fds=(fd,), capture_output=True, timeout=5)
            finally:
                os.close(fd)
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse(sentinel.exists(), "invalid cgroup descriptor must never fall back to unsandboxed exec")

    def test_supervisor_native_launcher_has_no_unsandboxed_fallback(self):
        source = HERE / "native" / "orbi-clone3-launcher.c"
        binary = self.root / "orbi-clone3-launcher"
        subprocess.run(["gcc", "-O2", "-Wall", "-Wextra", "-Werror", str(source), "-o", str(binary)], check=True)
        self.supervisor.close()
        def factory(worker_id):
            item = FakeCgroup(worker_id); self.cgroups[worker_id] = item; return item
        native = mod.LinuxWorkerSupervisor(self.root / "native-state.db", factory, native_launcher=binary)
        sentinel = self.root / "native-must-not-run"
        try:
            worker = native.start(["/usr/bin/touch", str(sentinel)])
            self.assertEqual(native.wait(worker, 5), 70)
            self.assertFalse(sentinel.exists())
            self.assertEqual(native.snapshot()[0][2], "exited")
        finally:
            native.close()
            self.supervisor = mod.LinuxWorkerSupervisor(self.root / "state.db", factory)

    def test_start_attaches_before_exec_and_wait_reaps(self):
        worker = self.supervisor.start(["/usr/bin/python3", "-c", "pass"])
        attached_pid = int((self.cgroups[worker].path / "attached_pid").read_text())
        self.assertGreater(attached_pid, 1)
        self.assertEqual(self.supervisor.wait(worker, 5), 0)
        self.assertTrue((self.cgroups[worker].path / "terminated").exists())
        self.assertEqual(self.supervisor.snapshot()[0][2], "exited")

    def test_stop_uses_pidfd_and_tears_down_group(self):
        worker = self.supervisor.start(["/usr/bin/python3", "-c", "import time; time.sleep(30)"])
        code = self.supervisor.stop(worker, 0.1)
        self.assertNotEqual(code, 0)
        self.assertTrue((self.cgroups[worker].path / "terminated").exists())
        self.assertEqual(self.supervisor.snapshot()[0][2], "exited")

    def test_argv_and_executable_are_bounded(self):
        with self.assertRaises(mod.RuntimeErrorClosed):
            self.supervisor.start(["python3", "-c", "pass"])
        with self.assertRaises(mod.RuntimeErrorClosed):
            self.supervisor.start(["/usr/bin/true", "\x00"])

    def test_recovered_active_worker_is_quarantined_not_signalled(self):
        self.supervisor.journal.reserve("stale", Path("/fake"))
        self.supervisor.journal.activate("stale", 99999999, 1)
        self.supervisor.close()
        def factory(_):
            raise AssertionError("recovery must not start or signal a worker")
        recovered = mod.LinuxWorkerSupervisor(self.root / "state.db", factory)
        self.supervisor = recovered
        try:
            row = [x for x in recovered.snapshot() if x[0] == "stale"][0]
            self.assertEqual(row[2], "quarantined")
            with self.assertRaises(mod.RuntimeErrorClosed):
                recovered.stop("stale")
        finally:
            recovered.close()

    def test_timeout_is_enforced_by_wait(self):
        worker = self.supervisor.start(["/usr/bin/python3", "-c", "import time; time.sleep(30)"], timeout_seconds=1)
        code = self.supervisor.wait(worker, 3)
        self.assertIsNotNone(code)
        self.assertTrue((self.cgroups[worker].path / "terminated").exists())

if __name__ == "__main__":
    unittest.main()
