#!/usr/bin/env python3
"""In-sandbox file/search helper. Receives one bounded JSON request on stdin."""
import base64
import json
import os
import stat
import sys

MAX_PATH = 1024
MAX_READ = 1024 * 1024
MAX_WRITE = 1024 * 1024
MAX_RESULTS = 256
MAX_DEPTH = 12
ROOT = "/workspace"


def strict_json_loads(raw):
    def reject_duplicate_keys(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError(f"duplicate JSON key: {key[:80]}")
            result[key] = value
        return result
    def reject_nonfinite(value):
        raise ValueError(f"non-finite JSON number is not permitted: {value}")
    return json.loads(raw, object_pairs_hook=reject_duplicate_keys,
                      parse_constant=reject_nonfinite)

def fail(message, code=2):
    print(json.dumps({"ok": False, "error": message}, separators=(",", ":")))
    raise SystemExit(code)

def split_path(value):
    if not isinstance(value, str) or not value or len(value.encode()) > MAX_PATH:
        raise ValueError("invalid path")
    if value.startswith("/") or "\\" in value or "\x00" in value:
        raise ValueError("absolute or invalid path")
    parts = value.split("/")
    if any(part in ("", ".", "..") for part in parts):
        raise ValueError("path traversal")
    return parts

def open_parent(parts):
    fd = os.open(ROOT, os.O_RDONLY | os.O_DIRECTORY)
    try:
        for part in parts[:-1]:
            next_fd = os.open(part, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=fd)
            os.close(fd)
            fd = next_fd
        return fd, parts[-1]
    except Exception:
        os.close(fd)
        raise

def read_file(path, limit):
    if type(limit) is not int or limit < 1 or limit > MAX_READ:
        raise ValueError("read limit")
    parts = split_path(path)
    parent, name = open_parent(parts)
    try:
        fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=parent)
        try:
            st = os.fstat(fd)
            if not stat.S_ISREG(st.st_mode) or st.st_size > limit:
                raise ValueError("not a regular file or exceeds read limit")
            data = os.read(fd, limit + 1)
            if len(data) > limit:
                raise ValueError("read limit exceeded")
            return {"ok": True, "data": base64.b64encode(data).decode("ascii")}
        finally:
            os.close(fd)
    finally:
        os.close(parent)

def write_file(path, content, create_only):
    parts = split_path(path)
    data = base64.b64decode(content, validate=True)
    if not data or len(data) > MAX_WRITE:
        raise ValueError("write limit")
    parent, name = open_parent(parts)
    try:
        flags = os.O_WRONLY | os.O_CREAT | os.O_NOFOLLOW | os.O_NONBLOCK
        flags |= os.O_EXCL if create_only else os.O_TRUNC
        fd = os.open(name, flags, 0o600, dir_fd=parent)
        try:
            st = os.fstat(fd)
            if not stat.S_ISREG(st.st_mode):
                raise ValueError("not a regular file")
            view = memoryview(data)
            while view:
                written = os.write(fd, view)
                if written <= 0:
                    raise OSError("short write")
                view = view[written:]
            os.fsync(fd)
        finally:
            os.close(fd)
    finally:
        os.close(parent)
    return {"ok": True}

def search_files(directory, query, limit):
    parts = split_path(directory)
    if not isinstance(query, str) or not query or len(query.encode()) > 4096:
        raise ValueError("invalid query")
    if type(limit) is not int or limit < 1 or limit > MAX_RESULTS:
        raise ValueError("result limit")
    base = os.open(ROOT, os.O_RDONLY | os.O_DIRECTORY)
    try:
        for part in parts:
            next_fd = os.open(part, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=base)
            os.close(base)
            base = next_fd
        hits = []
        stack = [(base, directory, 0, False)]
        while stack and len(hits) < limit:
            dir_fd, rel, depth, owned = stack.pop()
            try:
                for entry in os.scandir(dir_fd):
                    if len(hits) >= limit:
                        break
                    if entry.name in (".", "..") or entry.is_symlink():
                        continue
                    child_rel = rel + "/" + entry.name
                    if entry.is_dir(follow_symlinks=False) and depth < MAX_DEPTH:
                        child_fd = os.open(entry.name, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=dir_fd)
                        stack.append((child_fd, child_rel, depth + 1, True))
                    elif entry.is_file(follow_symlinks=False):
                        if query.casefold() in entry.name.casefold():
                            hits.append({"path": child_rel, "line": 0, "preview": entry.name[:240]})
                            continue
                        try:
                            fd = os.open(entry.name, os.O_RDONLY | os.O_NOFOLLOW, dir_fd=dir_fd)
                            try:
                                st = os.fstat(fd)
                                if not stat.S_ISREG(st.st_mode) or st.st_size > 1024 * 1024:
                                    continue
                                raw = os.read(fd, 1024 * 1024)
                            finally:
                                os.close(fd)
                            for line_no, line in enumerate(raw.decode("utf-8", "replace").splitlines(), 1):
                                if query.casefold() in line.casefold():
                                    hits.append({"path": child_rel, "line": line_no, "preview": line[:240]})
                                    if len(hits) >= limit:
                                        break
                        except (OSError, UnicodeError):
                            continue
            finally:
                if owned:
                    os.close(dir_fd)
        return {"ok": True, "hits": hits}
    finally:
        os.close(base)

def main():
    try:
        raw = sys.stdin.buffer.read(2 * 1024 * 1024 + 1)
        if len(raw) > 2 * 1024 * 1024:
            raise ValueError("request too large")
        req = strict_json_loads(raw)
        if not isinstance(req, dict):
            raise ValueError("request must be a JSON object")
        op = req.get("op")
        if op == "read":
            result = read_file(req.get("path"), req.get("max_bytes"))
        elif op == "write":
            result = write_file(req.get("path"), req.get("content_b64"), req.get("create_only") is True)
        elif op == "search":
            result = search_files(req.get("directory"), req.get("query"), req.get("max_results"))
        else:
            raise ValueError("unsupported operation")
        print(json.dumps(result, separators=(",", ":")))
    except Exception as exc:
        fail(str(exc)[:240])

if __name__ == "__main__":
    main()
