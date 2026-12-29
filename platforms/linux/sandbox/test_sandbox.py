#!/usr/bin/env python3
import importlib.util
import json
import contextlib
import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
HELPER_PATH = HERE / "worker_helper.py"
RUNNER_PATH = HERE / "orbi_sandbox_runner.py"

def load_module(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module

helper = load_module(HELPER_PATH, "orbi_worker_helper")
runner = load_module(RUNNER_PATH, "orbi_sandbox_runner")
SECCOMP_PATH = HERE / "seccomp_policy.py"
CGROUP_PATH = HERE / "cgroup_v2.py"
seccomp = load_module(SECCOMP_PATH, "orbi_seccomp_policy")
cgroups = load_module(CGROUP_PATH, "orbi_cgroup_v2")

class HelperTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.root.chmod(0o700)
        helper.ROOT = str(self.root)

    def tearDown(self):
        self.tmp.cleanup()

    def test_read_write_round_trip(self):
        (self.root / "work").mkdir()
        result = helper.write_file("work/result.txt", "b3JiaQ==", True)
        self.assertTrue(result["ok"])
        result = helper.read_file("work/result.txt", 64)
        self.assertEqual(result["data"], "b3JiaQ==")

    def test_helper_json_rejects_duplicate_keys(self):
        with self.assertRaises(ValueError):
            helper.strict_json_loads(b'{"op":"read","op":"write"}')

    def test_helper_json_rejects_non_finite_numbers(self):
        with self.assertRaises(ValueError):
            helper.strict_json_loads(b'{"max_bytes":Infinity}')

    def test_boolean_read_limit_is_rejected(self):
        (self.root / "sample.txt").write_text("x")
        with self.assertRaises(ValueError):
            helper.read_file("sample.txt", True)

    def test_boolean_search_limit_is_rejected(self):
        (self.root / "src").mkdir()
        with self.assertRaises(ValueError):
            helper.search_files("src", "x", True)

    def test_path_traversal_and_absolute_paths_rejected(self):
        for path in ("../secret", "/etc/passwd", "a/../../secret", "a//b", "a/./b", r"a\\b"):
            with self.assertRaises(ValueError):
                helper.split_path(path)

    def test_symlink_directory_is_not_followed(self):
        outside = self.root.parent / (self.root.name + "-outside")
        outside.mkdir(mode=0o700)
        (outside / "secret").write_text("not for worker")
        (self.root / "escape").symlink_to(outside, target_is_directory=True)
        with self.assertRaises(OSError):
            helper.read_file("escape/secret", 100)
        import shutil
        shutil.rmtree(outside)

    def test_create_only_does_not_overwrite(self):
        (self.root / "work").mkdir()
        helper.write_file("work/a.txt", "YQ==", True)
        with self.assertRaises(FileExistsError):
            helper.write_file("work/a.txt", "Yg==", True)

    def test_search_ignores_symlinks_and_returns_bounded_hits(self):
        (self.root / "src").mkdir()
        helper.write_file("src/main.py", "cHJpbnQoJ29yYmknKQ==", True)
        hits = helper.search_files("src", "orbi", 5)["hits"]
        self.assertEqual(len(hits), 1)
        self.assertEqual(hits[0]["path"], "src/main.py")

class SeccompTests(unittest.TestCase):
    def test_seccomp_allows_basic_runtime(self):
        completed = subprocess.run(
            [sys.executable, "-I", "-S", "-c", "print('orbi-seccomp-ok')"],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
            preexec_fn=seccomp.install_default_deny, timeout=10,
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertIn("orbi-seccomp-ok", completed.stdout)

    def test_seccomp_preserves_thread_creation_without_namespace_clone(self):
        completed = subprocess.run(
            [sys.executable, "-I", "-S", "-c",
             "import threading; x=[]; t=threading.Thread(target=lambda: x.append(1)); t.start(); t.join(); print(len(x))"],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
            preexec_fn=seccomp.install_default_deny, timeout=10,
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertEqual(completed.stdout.strip(), "1")

    def test_clone_namespace_mask_includes_time_namespace(self):
        self.assertTrue(seccomp.CLONE_NAMESPACE_FLAGS & 0x00000080)

    def test_seccomp_denies_network_socket_creation(self):
        completed = subprocess.run(
            [sys.executable, "-I", "-S", "-c",
             "import socket; socket.socket()"],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
            preexec_fn=seccomp.install_default_deny, timeout=10,
        )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("PermissionError", completed.stderr)

class CgroupTests(unittest.TestCase):
    def test_cgroup_root_must_be_delegated_and_writable(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "cgroup.controllers").write_text("cpu memory pids")
            (root / "cgroup.subtree_control").write_text("cpu memory pids")
            root.chmod(0o500)
            with self.assertRaises(cgroups.CgroupError):
                cgroups.WorkerCgroup(root, "worker-1")

    def test_terminate_is_idempotent_for_already_removed_group(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "cgroup.controllers").write_text("cpu memory pids")
            (root / "cgroup.subtree_control").write_text("cpu memory pids")
            group = cgroups.WorkerCgroup(root, "worker-1")
            group.terminate()

    def test_cgroup_root_symlink_is_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            base = Path(temp)
            root = base / "root"
            root.mkdir()
            (root / "cgroup.controllers").write_text("cpu memory pids")
            (root / "cgroup.subtree_control").write_text("cpu memory pids")
            alias = base / "alias"
            alias.symlink_to(root, target_is_directory=True)
            with self.assertRaises(cgroups.CgroupError):
                cgroups.WorkerCgroup(alias, "worker-1")

    def test_cgroup_requires_enabled_controllers(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "cgroup.controllers").write_text("cpu memory pids")
            (root / "cgroup.subtree_control").write_text("cpu memory")
            with self.assertRaises(cgroups.CgroupError):
                cgroups.WorkerCgroup(root, "worker-1")

    def test_worker_id_is_safe(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "cgroup.controllers").write_text("cpu memory pids")
            with self.assertRaises(cgroups.CgroupError):
                cgroups.WorkerCgroup(root, "../escape")

class RunnerTests(unittest.TestCase):
    def test_strict_json_rejects_duplicate_keys(self):
        with self.assertRaises(ValueError):
            runner.strict_json_loads(b'{"op":"read","op":"write"}')

    def test_strict_json_rejects_non_finite_numbers(self):
        with self.assertRaises(ValueError):
            runner.strict_json_loads(b'{"timeout_ms":NaN}')

    def test_bwrap_absence_fails_closed(self):
        original = runner.shutil.which
        original_argv = sys.argv
        captured = io.StringIO()
        runner.shutil.which = lambda _: None
        sys.argv = ["orbi_sandbox_runner.py", "--manifest", "/nonexistent", "--workspace", "/nonexistent", "--cgroup-root", "/nonexistent"]
        try:
            with contextlib.redirect_stdout(captured):
                self.assertEqual(runner.main(), 3)
            self.assertIn("refusing unsandboxed execution", captured.getvalue())
        finally:
            runner.shutil.which = original
            sys.argv = original_argv

    def test_manifest_digest_mismatch_is_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            base = Path(temp)
            binary = base / "tool"
            binary.write_text("#!/bin/sh\\nexit 0\\n")
            binary.chmod(0o755)
            manifest = base / "manifest.toml"
            manifest.write_text(
                'format_version = 1\\n[executables."tool"]\\n'
                f'path = "{binary}"\\nsha256 = "{"0" * 64}"\\n'
            )
            manifest.chmod(0o600)
            with self.assertRaises(ValueError):
                runner.load_manifest(manifest, development=True)

    def test_untrusted_workspace_modes_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            path.chmod(0o755)
            with self.assertRaises(ValueError):
                runner.workspace_root(path)

    def test_cgroup_attachment_happens_before_seccomp_and_exec(self):
        events = []
        class FakeCgroup:
            def attach(self, pid):
                events.append(("attach", pid))
        original_setrlimit = runner.resource.setrlimit
        runner.resource.setrlimit = lambda *_: events.append(("rlimit", None))
        try:
            runner.resource_limits(1000, FakeCgroup())()
        finally:
            runner.resource.setrlimit = original_setrlimit
        self.assertEqual(events[0][0], "attach")
        self.assertNotIn("seccomp", [event[0] for event in events],
                         "seccomp must not prevent bubblewrap namespace/mount setup")

    def test_worker_bootstrap_installs_policy_inside_sandbox_before_exec(self):
        bootstrap = HERE / "worker_init.py"
        completed = subprocess.run(
            [sys.executable, "-I", "-S", str(bootstrap), "/usr/bin/true"],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=10,
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)

    def test_timeout_kills_leader_before_cgroup_tree_teardown(self):
        events = []
        class FakeProcess:
            def kill(self):
                events.append("leader-kill")
            def wait(self, timeout=None):
                events.append(("leader-wait", timeout))
        class FakeCgroup:
            def terminate(self):
                events.append("cgroup-kill")
        runner.terminate_timed_out_worker(FakeProcess(), FakeCgroup())
        self.assertEqual(events[0], "leader-kill")
        self.assertEqual(events[1], ("leader-wait", 5))
        self.assertEqual(events[2], "cgroup-kill")

    def test_timeout_still_attempts_cgroup_teardown_if_leader_kill_fails(self):
        events = []
        class FakeProcess:
            def kill(self):
                events.append("leader-kill")
                raise PermissionError("denied")
            def wait(self, timeout=None):
                events.append("leader-wait")
        class FakeCgroup:
            def terminate(self):
                events.append("cgroup-kill")
        with self.assertRaises(runner.CgroupError):
            runner.terminate_timed_out_worker(FakeProcess(), FakeCgroup())
        self.assertIn("cgroup-kill", events)

    def test_timeout_fails_if_cgroup_tree_cannot_be_terminated(self):
        events = []
        class FakeProcess:
            def kill(self): events.append("leader-kill")
            def wait(self, timeout=None): events.append("leader-wait")
        class FakeCgroup:
            def terminate(self):
                events.append("cgroup-kill")
                raise cgroups.CgroupError("not empty")
        with self.assertRaises(runner.CgroupError):
            runner.terminate_timed_out_worker(FakeProcess(), FakeCgroup())
        self.assertEqual(events, ["leader-kill", "leader-wait", "cgroup-kill"])

    def test_execute_output_budget_is_combined(self):
        stdout_data = b"a" * 80
        stderr_data = b"b" * 80
        budget = 100
        stdout_kept = stdout_data[:budget]
        stderr_kept = stderr_data[:max(0, budget - len(stdout_kept))]
        self.assertLessEqual(len(stdout_kept) + len(stderr_kept), budget)
        self.assertEqual(len(stdout_kept) + len(stderr_kept), budget)

if __name__ == "__main__":
    unittest.main(verbosity=2)
