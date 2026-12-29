#!/usr/bin/env python3
"""Install worker-only privilege and syscall restrictions, then exec the task.

This bootstrap runs *inside* the bubblewrap namespace. Applying seccomp in the
outer Popen pre-exec hook would prevent bubblewrap from creating namespaces and
mounts, so the policy is deliberately installed only after sandbox setup.
"""
from __future__ import annotations
import ctypes
import errno
import os
import sys

# -I excludes the script directory; this is a read-only, manifest-trusted mount.
sys.path.insert(0, os.path.dirname(os.path.realpath(__file__)))

from seccomp_policy import install_default_deny, SeccompError


def main() -> int:
    if len(sys.argv) < 2 or not sys.argv[1] or "\x00" in sys.argv[1]:
        print("worker bootstrap requires an executable", file=sys.stderr)
        return 126
    libc = ctypes.CDLL(None, use_errno=True)
    if libc.prctl(38, 1, 0, 0, 0) != 0:  # PR_SET_NO_NEW_PRIVS
        error = ctypes.get_errno()
        print(f"PR_SET_NO_NEW_PRIVS failed: {os.strerror(error)}", file=sys.stderr)
        return 126
    try:
        install_default_deny()
    except SeccompError as exc:
        print(f"seccomp installation failed: {exc}", file=sys.stderr)
        return 126
    try:
        os.execv(sys.argv[1], sys.argv[1:])
    except OSError as exc:
        print(f"worker exec failed: {exc}", file=sys.stderr)
        return 126


if __name__ == "__main__":
    raise SystemExit(main())
