#!/usr/bin/env python3
"""Linux process supervisor reference backend for Orbi OS.

This is a privileged-host adapter, not a security boundary by itself. Callers
must supply a trusted sandbox launcher command (normally orbi_sandbox_runner),
a delegated cgroup-v2 root, and a supervisor-owned journal directory.
"""
from __future__ import annotations

import os
import select
import signal
import stat
import sqlite3
import subprocess
import threading
import time
import uuid
from pathlib import Path
from typing import Callable, Protocol


class RuntimeErrorClosed(RuntimeError):
    pass


class Cgroup(Protocol):
    path: Path
    def create(self, *, memory_max: int, cpu_max: str, pids_max: int) -> None: ...
    def attach(self, pid: int) -> None: ...
    def terminate(self) -> None: ...


class ProcessRecord:
    def __init__(self, worker_id: str, pid: int, start_ticks: int,
                 process: subprocess.Popen, pidfd: int, cgroup: Cgroup, deadline: float):
        self.worker_id = worker_id
        self.pid = pid
        self.start_ticks = start_ticks
        self.process = process
        self.pidfd = pidfd
        self.cgroup = cgroup
        self.deadline = deadline


class SupervisorJournal:
    """SQLite WAL journal; uncertain active records are quarantined on restart."""
    def __init__(self, path: Path):
        if path.is_symlink():
            raise RuntimeErrorClosed("journal path may not be a symlink")
        path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        if path.parent.stat().st_mode & 0o022:
            raise RuntimeErrorClosed("journal directory must not be group/world writable")
        self.db = sqlite3.connect(path, isolation_level=None, check_same_thread=False)
        self.db.execute("PRAGMA journal_mode=WAL")
        self.db.execute("PRAGMA synchronous=FULL")
        self.db.execute("PRAGMA foreign_keys=ON")
        self.db.execute("""CREATE TABLE IF NOT EXISTS workers (
            worker_id TEXT PRIMARY KEY, pid INTEGER NOT NULL, start_ticks INTEGER NOT NULL,
            cgroup_path TEXT NOT NULL, state TEXT NOT NULL, created_ns INTEGER NOT NULL,
            updated_ns INTEGER NOT NULL, exit_code INTEGER, detail TEXT NOT NULL DEFAULT ''
        )""")
        # Never signal a PID recovered from disk: after supervisor restart it
        # may have been reused. Mark uncertainty and require operator cleanup.
        self.db.execute("BEGIN IMMEDIATE")
        try:
            self.db.execute("UPDATE workers SET state='quarantined', updated_ns=?, detail='supervisor restart: process identity must be reconciled' WHERE state IN ('starting','running','stopping')", (time.time_ns(),))
            self.db.execute("COMMIT")
        except Exception:
            self.db.execute("ROLLBACK")
            raise

    def reserve(self, worker_id: str, cgroup: Path) -> None:
        """Persist launch intent before creating a child process."""
        now = time.time_ns()
        self.db.execute("INSERT INTO workers(worker_id,pid,start_ticks,cgroup_path,state,created_ns,updated_ns) VALUES(?,?,?,?,?,?,?)",
                        (worker_id, 0, 0, str(cgroup), "starting", now, now))

    def activate(self, worker_id: str, pid: int, ticks: int) -> None:
        cur = self.db.execute("UPDATE workers SET pid=?,start_ticks=?,state='running',updated_ns=? WHERE worker_id=? AND state='starting'",
                              (pid, ticks, time.time_ns(), worker_id))
        if cur.rowcount != 1:
            raise RuntimeErrorClosed("worker activation journal transition rejected")

    def transition(self, worker_id: str, state: str, *, exit_code: int | None = None, detail: str = "") -> None:
        cur = self.db.execute("UPDATE workers SET state=?,updated_ns=?,exit_code=?,detail=? WHERE worker_id=? AND state IN ('starting','running','stopping')",
                              (state, time.time_ns(), exit_code, detail[:512], worker_id))
        if cur.rowcount != 1:
            raise RuntimeErrorClosed("worker journal transition rejected")

    def snapshot(self) -> list[tuple]:
        return self.db.execute("SELECT worker_id,pid,state,exit_code,detail FROM workers ORDER BY created_ns").fetchall()

    def close(self) -> None:
        self.db.close()


def proc_start_ticks(pid: int) -> int:
    """Linux /proc starttime field, used with pidfd for identity diagnostics."""
    raw = Path(f"/proc/{pid}/stat").read_text()
    # comm is parenthesized and may contain spaces or ')'; split after final ')'.
    tail = raw[raw.rfind(")") + 2:].split()
    return int(tail[19])  # field 22 overall; tail begins at field 3


class LinuxWorkerSupervisor:
    def __init__(self, journal_path: Path, cgroup_factory: Callable[[str], Cgroup], *,
                 memory_max: int = 512 * 1024 * 1024, cpu_max: str = "50000 100000",
                 pids_max: int = 32, native_launcher: Path | None = None):
        if not hasattr(os, "pidfd_open") or not hasattr(signal, "pidfd_send_signal"):
            raise RuntimeErrorClosed("kernel/Python pidfd_open and pidfd_send_signal support is required")
        self.journal = SupervisorJournal(journal_path)
        self.cgroup_factory = cgroup_factory
        self.memory_max, self.cpu_max, self.pids_max = memory_max, cpu_max, pids_max
        self.native_launcher = native_launcher
        if native_launcher is not None:
            try:
                launcher_stat = native_launcher.lstat()
            except OSError as exc:
                raise RuntimeErrorClosed("native clone3 launcher is unavailable") from exc
            if (not native_launcher.is_absolute() or not stat.S_ISREG(launcher_stat.st_mode)
                    or launcher_stat.st_mode & 0o022 or launcher_stat.st_uid not in (0, os.geteuid())
                    or not os.access(native_launcher, os.X_OK)):
                raise RuntimeErrorClosed("native launcher must be a protected, non-symlink executable")
        self._records: dict[str, ProcessRecord] = {}
        self._lock = threading.RLock()

    def start(self, command: list[str], *, timeout_seconds: int = 300) -> str:
        if not command or len(command) > 128 or any(not isinstance(x, str) or not x or "\x00" in x or len(x) > 16384 for x in command):
            raise RuntimeErrorClosed("invalid bounded argv")
        if not Path(command[0]).is_absolute() or timeout_seconds < 1 or timeout_seconds > 3600:
            raise RuntimeErrorClosed("absolute executable and bounded timeout required")
        worker_id = uuid.uuid4().hex
        cgroup = self.cgroup_factory(worker_id)
        self.journal.reserve(worker_id, cgroup.path)
        def attach_before_exec() -> None:
            # Popen's child-side pre-exec hook runs before exec. This narrows
            # the escape window but is not clone3(CLONE_INTO_CGROUP).
            cgroup.attach(os.getpid())
            os.umask(0o077)
        process = None
        pidfd = None
        try:
            cgroup.create(memory_max=self.memory_max, cpu_max=self.cpu_max, pids_max=self.pids_max)
            if self.native_launcher is not None:
                # The trusted helper uses clone3(CLONE_INTO_CGROUP|CLONE_PIDFD).
                # No fork-to-cgroup-attach interval exists for the worker.
                cgroup_fd = os.open(cgroup.path, os.O_RDONLY | os.O_DIRECTORY | os.O_CLOEXEC | os.O_NOFOLLOW)
                try:
                    launch_argv = [str(self.native_launcher), "--cgroup-fd", str(cgroup_fd),
                                   "--timeout-ms", str(timeout_seconds * 1000), "--", *command]
                    process = subprocess.Popen(launch_argv, stdin=subprocess.DEVNULL,
                        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, close_fds=True,
                        pass_fds=(cgroup_fd,), start_new_session=True,
                        env={"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8"})
                finally:
                    os.close(cgroup_fd)
            else:
                # Development-only fallback; it retains a fork-to-attach race.
                process = subprocess.Popen(command, stdin=subprocess.DEVNULL,
                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                    close_fds=True, start_new_session=True, preexec_fn=attach_before_exec,
                    env={"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8"})
            ticks = proc_start_ticks(process.pid)
            pidfd = os.pidfd_open(process.pid, 0)
            with self._lock:
                self.journal.activate(worker_id, process.pid, ticks)
                self._records[worker_id] = ProcessRecord(worker_id, process.pid, ticks, process, pidfd, cgroup, time.monotonic() + timeout_seconds)
            return worker_id
        except Exception:
            if pidfd is not None:
                os.close(pidfd)
            if process is not None:
                try: process.kill()
                except ProcessLookupError: pass
                process.wait(timeout=5)
            cleanup_error = None
            try: cgroup.terminate()
            except Exception as exc: cleanup_error = exc
            try:
                self.journal.transition(worker_id, "quarantined" if cleanup_error else "exited",
                                        detail=f"launch failed; cleanup uncertain: {cleanup_error}" if cleanup_error else "launch failed before activation")
            except Exception:
                pass
            raise

    def wait(self, worker_id: str, timeout: float | None = None) -> int | None:
        with self._lock:
            record = self._records.get(worker_id)
        if record is None:
            raise RuntimeErrorClosed("unknown or recovered worker; refusing PID-based wait")
        poller = select.poll()
        poller.register(record.pidfd, select.POLLIN | select.POLLHUP | select.POLLERR)
        remaining = max(0.0, record.deadline - time.monotonic())
        wait_for = remaining if timeout is None else min(remaining, max(0.0, timeout))
        # Round up so a sub-millisecond truncation cannot return just before the deadline.
        if not poller.poll(max(0, int(wait_for * 1000 + 0.999))):
            if time.monotonic() >= record.deadline:
                return self.stop(worker_id)
            return None
        code = record.process.wait(timeout=0)
        self._finish(record, code)
        return code

    def stop(self, worker_id: str, grace_seconds: float = 2.0) -> int:
        with self._lock:
            record = self._records.get(worker_id)
            if record is None:
                raise RuntimeErrorClosed("unknown or recovered worker; manual reconciliation required")
            self.journal.transition(worker_id, "stopping")
        try:
            signal.pidfd_send_signal(record.pidfd, signal.SIGTERM)
            try:
                code = record.process.wait(timeout=max(0.0, grace_seconds))
            except subprocess.TimeoutExpired:
                # pidfd signal targets the process identity, not a recycled PID.
                signal.pidfd_send_signal(record.pidfd, signal.SIGKILL)
                code = record.process.wait(timeout=5)
            record.cgroup.terminate()
            self._finish(record, code)
            return code
        except Exception as exc:
            try: self.journal.transition(worker_id, "quarantined", detail=f"stop/cleanup uncertain: {exc}")
            except Exception: pass
            raise RuntimeErrorClosed("worker cleanup uncertain; quarantined") from exc

    def _finish(self, record: ProcessRecord, code: int) -> None:
        try:
            record.cgroup.terminate()
            self.journal.transition(record.worker_id, "exited", exit_code=code)
        except Exception as exc:
            try: self.journal.transition(record.worker_id, "quarantined", detail=f"cgroup teardown failed: {exc}")
            except Exception: pass
            raise RuntimeErrorClosed("worker exited but cgroup cleanup uncertain") from exc
        finally:
            with self._lock:
                self._records.pop(record.worker_id, None)
            os.close(record.pidfd)

    def snapshot(self) -> list[tuple]:
        return self.journal.snapshot()

    def close(self) -> None:
        # Live children are deliberately not silently abandoned as reusable.
        # Caller must stop/reconcile before closing the supervisor.
        with self._lock:
            if self._records:
                raise RuntimeErrorClosed("active workers must be stopped before close")
        self.journal.close()
