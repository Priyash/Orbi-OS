# Linux sandbox hardening — milestone 3.5

## Launch ordering correction

The seccomp filter must not be installed in the outer `Popen(preexec_fn=...)`
for the bubblewrap process. That hook runs before `execve(bwrap)` and would
block bubblewrap's namespace and mount setup syscalls. The outer pre-exec hook
now performs only cgroup attachment and inherited rlimit setup. The cgroup
attachment therefore still precedes bubblewrap execution, while
`worker_init.py` applies `PR_SET_NO_NEW_PRIVS` and the default-deny seccomp
filter from inside the completed bubblewrap namespace, immediately before the
approved helper or executable is launched.

The bootstrap and seccomp policy are read-only mounted from the reviewed host
sandbox directory. Python is an explicit allowlisted runtime dependency for
both file operations and executable launch. The runtime manifest must include
the Python standard library, dynamic loader dependencies, and libseccomp shared
library (typically `libseccomp.so.2`) needed by the bootstrap. Missing runtime
components fail closed; there is no unsandboxed fallback.

## Output budget correction

`max_output_bytes` is now a combined stdout+stderr response budget. Stdout is
retained first and stderr receives only the remaining allowance. The response
cannot exceed the declared combined output cap.

## Validation

The test suite verifies that cgroup attachment happens in the outer pre-exec
hook without installing seccomp there, and executes the in-sandbox bootstrap
under the host kernel to confirm it can install the filter and exec a harmless
program. This does not replace an actual bubblewrap+cgroup integration test.
