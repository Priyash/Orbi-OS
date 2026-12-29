#!/usr/bin/env python3
"""Default-deny seccomp-BPF profile for Orbi Linux worker processes.

Requires libseccomp. Policy is applied in the forked child immediately before
exec. Unknown syscalls are denied with EPERM. Network socket creation, mount, namespace, ptrace, bpf, keyring, io_uring
and process-memory syscalls are not allowlisted.
"""
from __future__ import annotations
import ctypes
import ctypes.util
import errno

SCMP_ACT_ERRNO = 0x00050000 | errno.EPERM
SCMP_ACT_ALLOW = 0x7FFF0000
SCMP_CMP_MASKED_EQ = 7
SCMP_ACT_ERRNO_ENOSYS = 0x00050000 | errno.ENOSYS

# Namespace creation is forbidden even though ordinary process/thread clone
# remains available. clone3 is forced to ENOSYS so libc can fall back to the
# legacy clone syscall, whose namespace flags are filtered below.
CLONE_NAMESPACE_FLAGS = (
    0x00000080 |  # CLONE_NEWTIME
    0x00020000 |  # CLONE_NEWNS
    0x02000000 |  # CLONE_NEWCGROUP
    0x04000000 |  # CLONE_NEWUTS
    0x08000000 |  # CLONE_NEWIPC
    0x10000000 |  # CLONE_NEWUSER
    0x20000000 |  # CLONE_NEWPID
    0x40000000    # CLONE_NEWNET
)

class ScmpArgCmp(ctypes.Structure):
    _fields_ = [
        ("arg", ctypes.c_uint),
        ("op", ctypes.c_int),
        ("datum_a", ctypes.c_uint64),
        ("datum_b", ctypes.c_uint64),
    ]

# Common Linux x86_64/aarch64 userspace syscalls needed by shells, CPython,
# git and normal CLI tools. This list is intentionally explicit and reviewed.
ALLOWED_SYSCALLS = (
    "read", "write", "readv", "writev", "pread64", "pwrite64",
    "openat", "close", "fstat", "newfstatat", "statx", "lseek",
    "mmap", "mprotect", "munmap", "mremap", "brk", "madvise",
    "rt_sigaction", "rt_sigprocmask", "rt_sigreturn", "sigaltstack",
    "ioctl", "fcntl", "dup", "dup2", "dup3", "pipe", "pipe2",
    "poll", "ppoll", "select", "pselect6", "epoll_create1",
    "epoll_ctl", "epoll_wait", "epoll_pwait",
    "getcwd", "chdir", "fchdir", "getdents64", "readlink", "readlinkat",
    "access", "faccessat", "faccessat2", "getrandom", "clock_gettime",
    "clock_nanosleep", "nanosleep", "sched_yield", "futex",
    "getpid", "getppid", "gettid", "getuid", "geteuid", "getgid",
    "getegid", "getgroups", "uname", "sysinfo",
    "arch_prctl", "set_tid_address", "set_robust_list", "rseq",
    "prctl", "prlimit64", "getrlimit", "setrlimit", "umask",
    "execve", "execveat", "wait4", "waitid", "exit", "exit_group",
    "kill", "tgkill", "tkill", "clone", "clone3",
    "mkdirat", "unlinkat", "renameat", "renameat2", "linkat", "symlinkat",
    "fchmod", "fchmodat", "fchown", "fchownat", "utimensat",
    "fsync", "fdatasync", "sync_file_range", "truncate", "ftruncate",
    "sendfile", "copy_file_range", "splice", "tee",
    "get_mempolicy", "sched_getaffinity", "sched_setaffinity",
    "restart_syscall", "gettimeofday", "times",
)

class SeccompError(RuntimeError):
    pass

def install_default_deny() -> None:
    # find_library may invoke ldconfig, which is intentionally not exposed in
    # the minimal worker namespace. The SONAME fallback lets the dynamic
    # loader resolve the library through the reviewed runtime mounts/cache.
    library = ctypes.util.find_library("seccomp") or "libseccomp.so.2"
    lib = ctypes.CDLL(library, use_errno=True)
    lib.seccomp_init.argtypes = [ctypes.c_uint32]
    lib.seccomp_init.restype = ctypes.c_void_p
    lib.seccomp_syscall_resolve_name.argtypes = [ctypes.c_char_p]
    lib.seccomp_syscall_resolve_name.restype = ctypes.c_int
    lib.seccomp_rule_add.argtypes = [ctypes.c_void_p, ctypes.c_uint32, ctypes.c_int, ctypes.c_uint]
    lib.seccomp_rule_add.restype = ctypes.c_int
    lib.seccomp_rule_add_array.argtypes = [
        ctypes.c_void_p, ctypes.c_uint32, ctypes.c_int, ctypes.c_uint,
        ctypes.POINTER(ScmpArgCmp),
    ]
    lib.seccomp_rule_add_array.restype = ctypes.c_int
    lib.seccomp_load.argtypes = [ctypes.c_void_p]
    lib.seccomp_load.restype = ctypes.c_int
    lib.seccomp_release.argtypes = [ctypes.c_void_p]
    lib.seccomp_release.restype = None

    context = lib.seccomp_init(SCMP_ACT_ERRNO)
    if not context:
        raise SeccompError("seccomp_init failed")
    try:
        for name in ALLOWED_SYSCALLS:
            number = lib.seccomp_syscall_resolve_name(name.encode())
            if number < 0:
                # Architecture-dependent calls can legitimately be absent.
                continue
            if name == "clone":
                # Permit process/thread clone only when no namespace flag is
                # present. Unfiltered clone would bypass the unshare denial.
                comparison = ScmpArgCmp(0, SCMP_CMP_MASKED_EQ,
                                        CLONE_NAMESPACE_FLAGS, 0)
                result = lib.seccomp_rule_add_array(
                    context, SCMP_ACT_ALLOW, number, 1,
                    ctypes.byref(comparison),
                )
            elif name == "clone3":
                # ENOSYS triggers libc's clone fallback; clone is then filtered.
                result = lib.seccomp_rule_add(
                    context, SCMP_ACT_ERRNO_ENOSYS, number, 0,
                )
            else:
                result = lib.seccomp_rule_add(context, SCMP_ACT_ALLOW, number, 0)
            if result != 0:
                raise SeccompError(f"failed to install syscall rule {name}: {result}")
        result = lib.seccomp_load(context)
        if result != 0:
            raise SeccompError(f"seccomp_load failed: {result}")
    finally:
        lib.seccomp_release(context)
