#!/usr/bin/env python3
"""Validate signed-off Orbi physical hardware qualification evidence profiles."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import sys

REQUIRED_GATES = (
    "uefi_firmware_entry",
    "authenticated_kernel_image",
    "exit_boot_services",
    "mmu_activation",
    "exception_vectors",
    "timer_interrupt",
    "smp_startup",
    "storage_io",
    "network_io",
    "secure_boot",
    "tpm_rollback",
    "update_recovery",
    "iommu_dma",
)
TIERS = {"experimental", "supported", "maintained"}
ARCHITECTURES = {"aarch64", "x86_64"}


class ProfileError(ValueError):
    pass


def _need(condition: bool, message: str) -> None:
    if not condition:
        raise ProfileError(message)


def validate_profile(profile: object, evidence_root: Path) -> list[str]:
    _need(isinstance(profile, dict), "profile must be a JSON object")
    assert isinstance(profile, dict)
    for field in ("board_id", "board_revision", "architecture", "firmware_version",
                  "support_tier", "physical", "tests"):
        _need(field in profile, f"missing required field: {field}")
    for field in ("board_id", "board_revision", "firmware_version"):
        _need(isinstance(profile[field], str) and bool(profile[field].strip()),
              f"{field} must be a non-empty string")
    _need(profile["architecture"] in ARCHITECTURES, "unsupported architecture")
    _need(profile["support_tier"] in TIERS, "unsupported support_tier")
    _need(type(profile["physical"]) is bool, "physical must be boolean")
    _need(isinstance(profile["tests"], dict), "tests must be an object")
    tests = profile["tests"]
    assert isinstance(tests, dict)
    errors: list[str] = []
    passed: set[str] = set()

    for gate, record in tests.items():
        _need(isinstance(gate, str) and gate, "test gate names must be non-empty strings")
        _need(isinstance(record, dict), f"{gate}: record must be an object")
        status = record.get("status")
        _need(status in {"pass", "fail", "blocked", "not_run"},
              f"{gate}: invalid status")
        if status != "pass":
            if status == "fail":
                errors.append(f"{gate}: failed")
            continue
        evidence = record.get("evidence")
        digest = record.get("sha256")
        _need(isinstance(evidence, str) and evidence, f"{gate}: passing test needs evidence")
        _need(isinstance(digest, str) and len(digest) == 64 and
              all(ch in "0123456789abcdef" for ch in digest),
              f"{gate}: sha256 must be 64 lowercase hex characters")
        rel = PurePosixPath(evidence)
        _need(not rel.is_absolute() and ".." not in rel.parts,
              f"{gate}: evidence path must stay inside evidence root")
        path = evidence_root.joinpath(*rel.parts).resolve()
        root = evidence_root.resolve()
        _need(path == root or root in path.parents,
              f"{gate}: evidence path escapes evidence root")
        _need(path.is_file(), f"{gate}: evidence file not found: {evidence}")
        actual = hashlib.sha256(path.read_bytes()).hexdigest()
        _need(actual == digest, f"{gate}: evidence SHA-256 mismatch")
        passed.add(gate)

    if profile["physical"]:
        _need(profile["support_tier"] != "experimental" or bool(passed),
              "physical experimental profile needs at least one passing evidence gate")
    else:
        _need(profile["support_tier"] == "experimental",
              "virtual platforms cannot be labelled supported or maintained")
        _need(not passed or all(gate.startswith("qemu_") for gate in passed),
              "virtual profile may only claim explicitly qemu_-prefixed passing gates")

    if profile["support_tier"] == "maintained":
        missing = sorted(set(REQUIRED_GATES) - passed)
        _need(profile["physical"], "maintained tier requires physical hardware")
        _need(not missing, "maintained tier missing passing gates: " + ", ".join(missing))
    if profile["support_tier"] == "supported":
        baseline = {"uefi_firmware_entry", "authenticated_kernel_image",
                    "exit_boot_services", "mmu_activation", "exception_vectors",
                    "secure_boot", "update_recovery"}
        missing = sorted(baseline - passed)
        _need(profile["physical"], "supported tier requires physical hardware")
        _need(not missing, "supported tier missing baseline gates: " + ", ".join(missing))
    _need(not errors, "qualification failures: " + "; ".join(errors))
    return sorted(passed)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", required=True, type=Path)
    parser.add_argument("--evidence-root", required=True, type=Path)
    args = parser.parse_args()
    try:
        profile = json.loads(args.profile.read_text(encoding="utf-8"))
        passed = validate_profile(profile, args.evidence_root)
    except (OSError, json.JSONDecodeError, ProfileError) as exc:
        print(f"hardware qualification: FAIL: {exc}", file=sys.stderr)
        return 1
    print(f"hardware qualification profile: VALID ({len(passed)} evidence-backed gates)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
