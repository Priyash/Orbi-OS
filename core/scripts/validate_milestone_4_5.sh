#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
"$ROOT/scripts/validate_milestone_4_4.sh"
cd "$ROOT"
PYTHONPATH=platform/orbi-fabric python3 -m unittest discover -s platform/orbi-fabric -p 'test_durable_fabric.py' -v
python3 -m py_compile platform/orbi-fabric/*.py scripts/*.py
python3 scripts/validate_project.py
