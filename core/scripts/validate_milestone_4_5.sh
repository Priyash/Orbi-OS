#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
"$ROOT/scripts/validate_milestone_4_4.sh"
cd "$ROOT"
PYTHONPATH=../fabric/runtime python3 -m unittest discover -s ../fabric/runtime -p 'test_durable_fabric.py' -v
python3 -m py_compile ../fabric/runtime/*.py scripts/*.py
python3 scripts/validate_project.py
