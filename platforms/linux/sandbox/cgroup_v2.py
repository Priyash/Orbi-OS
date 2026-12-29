#!/usr/bin/env python3
"""Delegated cgroup-v2 lifecycle helper for Orbi worker processes.

The manager never writes to the host root cgroup. It requires an explicitly
delegated, writable subtree owned by the Orbi supervisor. If unavailable, it
fails closed rather than claiming rlimits are equivalent to aggregate quotas.
"""
from __future__ import annotations
import os
from pathlib import Path
import re
import stat
import time

SAFE_ID = re.compile(r"^[a-zA-Z0-9_.-]{1,96}$")

class CgroupError(RuntimeError):
    pass

class WorkerCgroup:
    def __init__(self, delegated_root: Path, worker_id: str):
        if not SAFE_ID.fullmatch(worker_id):
            raise CgroupError("invalid worker ID")
        if delegated_root.is_symlink():
            raise CgroupError("delegated cgroup-v2 root may not be a symlink")
        self.root = delegated_root.resolve(strict=True)
        self.path = self.root / f"orbi-{worker_id}"
        if not self.root.is_dir():
            raise CgroupError("delegated cgroup-v2 root is unavailable")
        # os.access(..., W_OK) reports writable for uid 0 even when the
        # directory has no write permission bits. Check both the declared
        # delegation mode and the effective access result.
        mode = stat.S_IMODE(delegated_root.stat().st_mode)
        if mode & 0o222 == 0 or not os.access(delegated_root, os.W_OK):
            raise CgroupError("delegated cgroup-v2 root is not writable")
        controllers_file = self.root / "cgroup.controllers"
        subtree_file = self.root / "cgroup.subtree_control"
        if not controllers_file.is_file() or not subtree_file.is_file():
            raise CgroupError("delegated root is not a cgroup-v2 subtree")
        available = set(controllers_file.read_text().split())
        enabled = {item.lstrip("+") for item in subtree_file.read_text().split()}
        required = {"cpu", "memory", "pids"}
        if not required.issubset(available) or not required.issubset(enabled):
            raise CgroupError("delegated subtree must expose and enable cpu, memory and pids controllers")

    def create(self, *, memory_max: int, cpu_max: str, pids_max: int) -> None:
        if not 16 * 1024 * 1024 <= memory_max <= 16 * 1024**3:
            raise CgroupError("memory limit outside policy")
        if not re.fullmatch(r"[0-9]+ [0-9]+", cpu_max):
            raise CgroupError("cpu.max must be 'quota period'")
        quota, period = map(int, cpu_max.split())
        if quota < 1000 or period < 1000 or quota > period * 64:
            raise CgroupError("CPU quota outside policy")
        if not 1 <= pids_max <= 4096:
            raise CgroupError("pids limit outside policy")
        self.path.mkdir(mode=0o700)
        try:
            self._write("memory.max", str(memory_max))
            self._write("memory.oom.group", "1")
            self._write("cpu.max", cpu_max)
            self._write("pids.max", str(pids_max))
        except Exception:
            try: self.path.rmdir()
            except OSError: pass
            raise

    def attach(self, pid: int) -> None:
        if pid <= 1:
            raise CgroupError("invalid worker pid")
        self._write("cgroup.procs", str(pid))

    def stats(self) -> dict[str, str]:
        result = {}
        for name in ("memory.current", "memory.peak", "memory.events",
                     "cpu.stat", "pids.current", "pids.events"):
            path = self.path / name
            if path.exists():
                result[name] = path.read_text().strip()
        return result

    def terminate(self) -> None:
        # Cleanup is idempotent so timeout handling and the outer finally block
        # can both enforce teardown without masking the original result.
        if not self.path.exists():
            return
        kill = self.path / "cgroup.kill"
        if kill.exists():
            self._write("cgroup.kill", "1")
        deadline = time.monotonic() + 5.0
        current = self.path / "cgroup.procs"
        while current.exists() and current.read_text().strip():
            if time.monotonic() >= deadline:
                raise CgroupError(
                    f"worker cgroup {self.path} did not empty before cleanup deadline; quarantine required"
                )
            time.sleep(0.02)
        self.path.rmdir()

    def _write(self, name: str, value: str) -> None:
        target = self.path / name
        try:
            target.write_text(value)
        except OSError as exc:
            raise CgroupError(f"cannot configure {name}: {exc}") from exc
