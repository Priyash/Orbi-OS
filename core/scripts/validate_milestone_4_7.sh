#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
"$ROOT/scripts/validate_milestone_4_5.sh"
cd "$ROOT"
PYTHONPATH=platform/orbi-fabric python3 -m unittest discover -s platform/orbi-fabric -p 'test_node_protocol.py' -v
PYTHONPATH=platform/os-services python3 -m unittest discover -s platform/os-services -p 'test_system_services.py' -v
python3 -m py_compile platform/orbi-fabric/*.py platform/os-services/*.py scripts/*.py
python3 scripts/validate_project.py
