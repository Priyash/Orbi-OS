#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
python3 -m unittest discover -s platform/agent-runtime -p 'test_*.py' -v
python3 -m unittest discover -s platform/hardware-fabric -p 'test_*.py' -v
python3 -m unittest discover -s platform/platform-runtime -p 'test_*.py' -v
python3 -m unittest discover -s platform/orbi-fabric -p 'test_*.py' -v
python3 -m unittest discover -s platform/linux-supervisor -p 'test_*.py' -v
python3 -m unittest discover -s platform/linux-sandbox -p 'test_*.py' -v
python3 -m py_compile ../services/agent-os/reference/*.py ../fabric/hardware/*.py ../platforms/common/runtime/*.py ../fabric/runtime/*.py ../platforms/linux/supervisor/*.py ../platforms/linux/sandbox/*.py scripts/*.py
node --check ../apps/intent-horizon/App.js
python3 scripts/validate_project.py
