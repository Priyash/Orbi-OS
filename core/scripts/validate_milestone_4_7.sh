#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
"$ROOT/scripts/validate_milestone_4_5.sh"
cd "$ROOT"
PYTHONPATH=../fabric/runtime python3 -m unittest discover -s ../fabric/runtime -p 'test_node_protocol.py' -v
PYTHONPATH=../services/core python3 -m unittest discover -s ../services/core -p 'test_system_services.py' -v
python3 -m py_compile ../fabric/runtime/*.py ../services/core/*.py scripts/*.py
python3 scripts/validate_project.py
