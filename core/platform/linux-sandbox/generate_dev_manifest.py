#!/usr/bin/env python3
"""Generate a local development executable manifest for installed standard tools."""
import hashlib
import subprocess
import sysconfig
import json
from pathlib import Path
import shutil
import sys

ALLOWED = ("bash", "sh", "python3", "git", "cargo", "rustc")

def json_quote(value: str) -> str:
    return json.dumps(value)

def digest(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()

def runtime_mounts(binary: Path, name: str):
    mounts = set()
    try:
        result = subprocess.run(["ldd", str(binary)], text=True, capture_output=True, check=False)
        for line in result.stdout.splitlines():
            candidate = None
            if "=>" in line:
                candidate = line.split("=>", 1)[1].strip().split(" ", 1)[0]
            elif line.strip().startswith("/"):
                candidate = line.strip().split(" ", 1)[0]
            if candidate and candidate.startswith("/") and Path(candidate).exists():
                mounts.add(str(Path(candidate).resolve(strict=True)))
    except OSError:
        pass
    if name == "python3":
        probe = subprocess.run(
            [str(binary), "-I", "-S", "-c",
             "import sysconfig; print(sysconfig.get_paths()['stdlib']); print(sysconfig.get_paths()['platstdlib'])"],
            text=True, capture_output=True, check=False,
        )
        if probe.returncode != 0:
            raise RuntimeError(f"cannot inspect Python runtime for {binary}")
        for raw in probe.stdout.splitlines():
            candidate = Path(raw.strip())
            if candidate.exists():
                mounts.add(str(candidate.resolve(strict=True)))
    return sorted(mounts)

def main():
    output = Path(sys.argv[1] if len(sys.argv) > 1 else "orbi-dev-executables.toml")
    lines = ["format_version = 1", ""]
    found = 0
    for name in ALLOWED:
        preferred = Path("/usr/bin") / name
        path = str(preferred) if preferred.exists() else shutil.which(name)
        if not path:
            continue
        resolved = Path(path).resolve(strict=True)
        executable_stat = resolved.stat()
        if executable_stat.st_mode & (0o020 | 0o002):
            print(f"Skipping {name}: executable is group/world writable: {resolved}", file=sys.stderr)
            continue
        mounts = runtime_mounts(resolved, name)
        lines += [f'[executables."{name}"]', f'path = "{resolved}"', f'sha256 = "{digest(resolved)}"']
        if mounts:
            lines.append("runtime_mounts = [" + ", ".join(json_quote(m) for m in mounts) + "]")
        lines.append("")
        found += 1
    if not found:
        raise SystemExit("no allowlisted executable found")
    output.write_text("\n".join(lines))
    output.chmod(0o600)
    print(f"Wrote {output}. This is a user-owned development manifest; pass --development-manifest.")
    print("Production must install a root-owned, reviewed manifest and verify signed image provenance.")

if __name__ == "__main__":
    main()
