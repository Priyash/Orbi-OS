#!/usr/bin/env python3
"""Fail-closed Linux development sandbox runner using bubblewrap.

The caller must already have passed the Orbi Trust Authority capability check.
This process creates a new user, PID, IPC, UTS, cgroup and network namespace
through bubblewrap. No network namespace is shared with the host.
"""
from __future__ import annotations
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import resource
import shutil
import stat
import subprocess
import sys
import tempfile
import time
import tomllib
from cgroup_v2 import WorkerCgroup, CgroupError

MAX_REQUEST = 2 * 1024 * 1024
MAX_OUTPUT = 4 * 1024 * 1024
CGROUP_ROOT: Path | None = None
HELPER = Path(__file__).with_name("worker_helper.py")

def reject_duplicate_json_keys(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key[:80]}")
        result[key] = value
    return result

def reject_nonfinite_json(value):
    raise ValueError(f"non-finite JSON number is not permitted: {value}")

def strict_json_loads(raw: bytes):
    return json.loads(
        raw,
        object_pairs_hook=reject_duplicate_json_keys,
        parse_constant=reject_nonfinite_json,
    )

def error(message: str, code: int = 2) -> int:
    print(json.dumps({"ok": False, "error": message[:240]}, separators=(",", ":")))
    return code

def trusted_file(path: Path, *, require_root: bool) -> Path:
    if path.is_symlink():
        raise ValueError("manifest/helper may not be a symlink")
    resolved = path.resolve(strict=True)
    st = resolved.stat()
    if not stat.S_ISREG(st.st_mode):
        raise ValueError("manifest/helper must be a regular file")
    if st.st_mode & (stat.S_IWGRP | stat.S_IWOTH):
        raise ValueError("manifest/helper must not be group/world writable")
    if require_root and st.st_uid != 0:
        raise ValueError("production manifest must be root-owned")
    if not require_root and st.st_uid not in (0, os.getuid()):
        raise ValueError("helper/manifest must be root-owned or owned by the invoking user")
    return resolved

def workspace_root(path: Path) -> Path:
    if path.is_symlink():
        raise ValueError("workspace root may not be a symlink")
    resolved = path.resolve(strict=True)
    st = resolved.stat()
    if not stat.S_ISDIR(st.st_mode):
        raise ValueError("workspace must be a directory")
    if st.st_uid != os.getuid():
        raise ValueError("workspace must be owned by the worker uid")
    if st.st_mode & 0o077:
        raise ValueError("workspace must be private (mode 0700 or stricter)")
    if resolved == Path("/") or resolved == Path.home():
        raise ValueError("unsafe workspace root")
    return resolved

def load_manifest(path: Path, development: bool) -> dict:
    trusted_file(path, require_root=not development)
    data = tomllib.loads(path.read_text())
    if data.get("format_version") != 1 or not isinstance(data.get("executables"), dict):
        raise ValueError("invalid executable manifest")
    result = {}
    for image_id, item in data["executables"].items():
        if not image_id or len(image_id) > 128 or not all(c.isalnum() or c in "_-." for c in image_id):
            raise ValueError("invalid image id")
        binary = Path(item.get("path", ""))
        if not binary.is_absolute() or binary.is_symlink():
            raise ValueError("executable path must be absolute and not a symlink")
        binary = binary.resolve(strict=True)
        st = binary.stat()
        if not stat.S_ISREG(st.st_mode) or not (st.st_mode & stat.S_IXUSR):
            raise ValueError("executable must be a regular executable file")
        if st.st_mode & (stat.S_IWGRP | stat.S_IWOTH):
            raise ValueError("executable must not be group/world writable")
        if not development and st.st_uid != 0:
            raise ValueError("production executable image must be root-owned")
        h = hashlib.sha256()
        with binary.open("rb") as stream:
            for chunk in iter(lambda: stream.read(1024 * 1024), b""):
                h.update(chunk)
        if h.hexdigest() != item.get("sha256"):
            raise ValueError("executable image digest mismatch")
        runtime_mounts = []
        for raw_mount in item.get("runtime_mounts", []):
            source = Path(raw_mount)
            if not source.is_absolute() or source.is_symlink():
                raise ValueError("runtime mount must be absolute and not a symlink")
            source = source.resolve(strict=True)
            mount_stat = source.stat()
            if not (stat.S_ISREG(mount_stat.st_mode) or stat.S_ISDIR(mount_stat.st_mode)):
                raise ValueError("runtime mount must be a regular file or directory")
            if mount_stat.st_mode & (stat.S_IWGRP | stat.S_IWOTH):
                raise ValueError("runtime mount must not be group/world writable")
            if not development and mount_stat.st_uid != 0:
                raise ValueError("production runtime mount must be root-owned")
            runtime_mounts.append(source)
        result[image_id] = {"path": binary, "runtime_mounts": runtime_mounts}
    return result

def add_runtime_mounts(args: list[str], mounts: list[Path]) -> None:
    # Mount only the runtime dependencies named by the reviewed image manifest.
    # Do not expose the host's complete /usr tree to a shell worker.
    directories = set()
    for source in mounts:
        parent = source.parent
        while parent != Path("/"):
            directories.add(parent)
            parent = parent.parent
    for directory in sorted(directories, key=lambda p: (len(p.parts), str(p))):
        args += ["--dir", str(directory)]
    for source in sorted(set(mounts), key=lambda p: (len(p.parts), str(p))):
        args += ["--ro-bind", str(source), str(source)]

def resource_limits(timeout_ms: int, cgroup: WorkerCgroup):
    cpu_seconds = max(1, (timeout_ms + 999) // 1000)
    def apply():
        # Move the forked child into its aggregate quota before exec. Attaching
        # from the parent after Popen returns leaves a window for fork/exec work
        # to escape the cgroup limits. This runs before seccomp is installed.
        cgroup.attach(os.getpid())
        resource.setrlimit(resource.RLIMIT_CPU, (cpu_seconds, cpu_seconds + 1))
        resource.setrlimit(resource.RLIMIT_FSIZE, (MAX_OUTPUT, MAX_OUTPUT))
        resource.setrlimit(resource.RLIMIT_NOFILE, (64, 64))
        resource.setrlimit(resource.RLIMIT_NPROC, (32, 32))
        resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
        os.umask(0o077)
        # Do not install no_new_privs or seccomp here: this pre-exec hook runs
        # before bubblewrap itself, which still needs namespace/mount syscalls.
        # The in-sandbox worker_init.py installs both after bubblewrap setup.
        # Memory limit is inherited by all processes in this runner process tree.
        resource.setrlimit(resource.RLIMIT_AS, (1024 * 1024 * 1024, 1024 * 1024 * 1024))
    return apply

def bwrap_base(bwrap: str, workspace: Path) -> list[str]:
    # Intentionally do not mount /usr or /bin. Only each approved executable
    # and the runtime dependencies named in its immutable manifest are exposed.
    return [
        bwrap, "--unshare-all", "--die-with-parent", "--new-session",
        "--cap-drop", "ALL",
        "--proc", "/proc", "--dev", "/dev",
        "--tmpfs", "/tmp",
        "--dir", "/workspace",
        "--bind", str(workspace), "/workspace",
        "--chdir", "/workspace",
        "--clearenv", "--setenv", "PATH", "/orbi/bin",
        "--setenv", "HOME", "/tmp", "--setenv", "TMPDIR", "/tmp",
        "--setenv", "LANG", "C.UTF-8",
    ]

def terminate_timed_out_worker(process: subprocess.Popen, cgroup: WorkerCgroup) -> None:
    """Fence the direct child first, then kill every process in its cgroup.

    The direct-child kill is a fallback if cgroup.kill is unavailable or
    malfunctioning. The cgroup operation remains mandatory because descendants
    may outlive the direct child. Never turn a failed cgroup teardown into a
    successful task result.
    """
    direct_error = None
    try:
        process.kill()
    except ProcessLookupError:
        pass
    except Exception as exc:  # preserve cgroup teardown attempt
        direct_error = exc
    wait_error = None
    try:
        process.wait(timeout=5)
    except subprocess.TimeoutExpired as exc:
        wait_error = exc
    cgroup_error = None
    try:
        cgroup.terminate()
    except Exception as exc:
        cgroup_error = exc
    if cgroup_error is not None:
        raise CgroupError(f"worker cgroup teardown failed after timeout: {cgroup_error}") from cgroup_error
    if wait_error is not None:
        raise CgroupError("timed-out worker leader did not exit after kill") from wait_error
    if direct_error is not None:
        raise CgroupError(f"could not kill timed-out worker leader: {direct_error}") from direct_error


def run_request(req: dict, manifest: dict, workspace: Path, bwrap: str,
                *, development: bool = False) -> dict:
    op = req.get("op")
    timeout_ms = req.get("timeout_ms", 5000)
    if type(timeout_ms) is not int or not 1 <= timeout_ms <= 300_000:
        raise ValueError("invalid timeout")
    base = bwrap_base(bwrap, workspace)
    if op in ("read", "write", "search"):
        helper = trusted_file(HELPER, require_root=not development)
        worker_init = trusted_file(Path(__file__).with_name("worker_init.py"), require_root=not development)
        seccomp_policy = trusted_file(Path(__file__).with_name("seccomp_policy.py"), require_root=not development)
        python_image = manifest.get("python3")
        if python_image is None:
            raise ValueError("python3 helper runtime is not allowlisted in manifest")
        command = base + ["--dir", "/orbi"]
        add_runtime_mounts(command, python_image["runtime_mounts"])
        command += [
            "--ro-bind", str(python_image["path"]), "/orbi/python3",
            "--ro-bind", str(helper), "/orbi/worker_helper.py",
            "--ro-bind", str(worker_init), "/orbi/worker_init.py",
            "--ro-bind", str(seccomp_policy), "/orbi/seccomp_policy.py",
            "--", "/orbi/python3", "-I", "-S", "/orbi/worker_init.py",
            "/orbi/python3", "-I", "-S", "/orbi/worker_helper.py",
        ]
        payload = json.dumps(req, separators=(",", ":")).encode()
    elif op == "execute":
        image_id = req.get("image_id")
        image = manifest.get(image_id)
        if image is None:
            raise ValueError("executable image is not allowlisted")
        args = req.get("args", [])
        if not isinstance(args, list) or len(args) > 128 or any(not isinstance(x, str) or len(x.encode()) > 16384 or "\x00" in x for x in args):
            raise ValueError("invalid argv")
        stdin_b64 = req.get("stdin_b64", "")
        stdin = base64.b64decode(stdin_b64, validate=True)
        if len(stdin) > 1024 * 1024:
            raise ValueError("stdin limit")
        max_output = req.get("max_output_bytes", 65536)
        if type(max_output) is not int or not 1 <= max_output <= MAX_OUTPUT:
            raise ValueError("output limit")
        python_image = manifest.get("python3")
        if python_image is None:
            raise ValueError("python3 bootstrap runtime is not allowlisted in manifest")
        worker_init = trusted_file(Path(__file__).with_name("worker_init.py"), require_root=not development)
        seccomp_policy = trusted_file(Path(__file__).with_name("seccomp_policy.py"), require_root=not development)
        command = base + ["--dir", "/orbi"]
        add_runtime_mounts(command, python_image["runtime_mounts"] + image["runtime_mounts"])
        command += [
            "--ro-bind", str(python_image["path"]), "/orbi/python3",
            "--ro-bind", str(image["path"]), "/orbi-executable",
            "--ro-bind", str(worker_init), "/orbi/worker_init.py",
            "--ro-bind", str(seccomp_policy), "/orbi/seccomp_policy.py",
            "--", "/orbi/python3", "-I", "-S", "/orbi/worker_init.py",
            "/orbi-executable",
        ] + args
        payload = stdin
    else:
        raise ValueError("unsupported operation")

    started = time.monotonic()
    try:
        cgroup = WorkerCgroup(CGROUP_ROOT, f"worker-{os.getpid()}-{int(time.time_ns() % 100000000)}")
        cgroup.create(memory_max=1024 * 1024 * 1024, cpu_max="100000 100000",
                      pids_max=32)
        try:
            with tempfile.TemporaryFile() as stdout_file, tempfile.TemporaryFile() as stderr_file:
                process = subprocess.Popen(
                    command, stdin=subprocess.PIPE, stdout=stdout_file, stderr=stderr_file,
                    close_fds=True, start_new_session=True,
                    preexec_fn=resource_limits(timeout_ms, cgroup),
                )
                try:
                    process.communicate(input=payload, timeout=timeout_ms / 1000)
                except subprocess.TimeoutExpired:
                    terminate_timed_out_worker(process, cgroup)
                    return {"ok": True, "exit_code": None, "timed_out": True,
                            "stdout_b64": "", "stderr_b64": "", "truncated": True,
                            "runtime_ms": int((time.monotonic() - started) * 1000)}
                elapsed = int((time.monotonic() - started) * 1000)
                stdout_file.seek(0)
                stderr_file.seek(0)
                stdout_data = stdout_file.read(MAX_OUTPUT + 1)
                stderr_data = stderr_file.read(MAX_OUTPUT + 1)
                if len(stdout_data) > MAX_OUTPUT or len(stderr_data) > MAX_OUTPUT:
                    raise ValueError("sandbox output exceeded per-stream global cap")
                if op in ("read", "write", "search"):
                    response = json.loads(stdout_data)
                    if process.returncode != 0 or not response.get("ok"):
                        raise ValueError(response.get("error", "sandbox helper failed"))
                    return response
                # max_output_bytes is a combined budget, not a per-stream
                # allowance. Reserve stdout first and give stderr only the
                # remaining bytes so the response cannot exceed the contract.
                stdout_kept = stdout_data[:max_output]
                stderr_budget = max(0, max_output - len(stdout_kept))
                stderr_kept = stderr_data[:stderr_budget]
                truncated = (len(stdout_kept) != len(stdout_data) or
                             len(stderr_kept) != len(stderr_data))
                return {
                    "ok": True, "exit_code": process.returncode, "timed_out": False,
                    "stdout_b64": base64.b64encode(stdout_kept).decode(),
                    "stderr_b64": base64.b64encode(stderr_kept).decode(),
                    "truncated": truncated,
                    "runtime_ms": elapsed,
                }
        finally:
            # A failed teardown must turn the operation into a failure. Returning
            # a successful task result while descendants may still be alive
            # would violate the worker isolation contract. Leave the cgroup in
            # place for supervisor quarantine and incident inspection.
            cgroup.terminate()
    except subprocess.TimeoutExpired:
        return {"ok": True, "exit_code": None, "timed_out": True, "stdout_b64": "", "stderr_b64": "", "truncated": True,
                "runtime_ms": int((time.monotonic() - started) * 1000)}

def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--manifest", required=True, type=Path)
    parser.add_argument("--workspace", required=True, type=Path)
    parser.add_argument("--cgroup-root", required=True, type=Path,
                        help="supervisor-delegated writable cgroup-v2 subtree; never use /sys/fs/cgroup directly")
    parser.add_argument("--development-manifest", action="store_true",
                        help="allow a user-owned manifest for local development; not production trust")
    args = parser.parse_args()
    try:
        bwrap = shutil.which("bwrap")
        if not bwrap:
            return error("bubblewrap is unavailable; refusing unsandboxed execution", 3)
        workspace = workspace_root(args.workspace)
        manifest = load_manifest(args.manifest, args.development_manifest)
        # Validate delegated cgroup before accepting any execution request.
        WorkerCgroup(args.cgroup_root, "preflight")
        global CGROUP_ROOT
        CGROUP_ROOT = args.cgroup_root
        raw = sys.stdin.buffer.read(MAX_REQUEST + 1)
        if len(raw) > MAX_REQUEST:
            raise ValueError("request too large")
        request = strict_json_loads(raw)
        if not isinstance(request, dict):
            raise ValueError("request must be a JSON object")
        result = run_request(request, manifest, workspace, bwrap,
                             development=args.development_manifest)
        print(json.dumps(result, separators=(",", ":")))
        return 0
    except Exception as exc:
        return error(str(exc))

if __name__ == "__main__":
    raise SystemExit(main())
