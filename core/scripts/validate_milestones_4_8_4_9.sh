#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
python3 scripts/validate_project.py
python3 -m py_compile platform/kernel-boot/*.py platform/linux-sandbox/*.py platform/linux-supervisor/*.py platform/agent-runtime/*.py platform/hardware-fabric/*.py platform/platform-runtime/*.py platform/orbi-fabric/*.py platform/os-services/*.py platform/shell/*.py platform/update/*.py scripts/*.py
PYTHONPATH=platform/kernel-boot python3 -m unittest discover -s platform/kernel-boot -p 'test_*.py' -v
python3 -m unittest discover -s platform/linux-sandbox -p 'test_*.py' -v
python3 -m unittest discover -s platform/linux-supervisor -p 'test_*.py' -v
PYTHONPATH=platform/agent-runtime python3 -m unittest discover -s platform/agent-runtime -p 'test_*.py' -v
PYTHONPATH=platform/hardware-fabric python3 -m unittest discover -s platform/hardware-fabric -p 'test_*.py' -v
PYTHONPATH=platform/platform-runtime python3 -m unittest discover -s platform/platform-runtime -p 'test_*.py' -v
PYTHONPATH=platform/orbi-fabric python3 -m unittest discover -s platform/orbi-fabric -p 'test_*.py' -v
PYTHONPATH=platform/os-services python3 -m unittest discover -s platform/os-services -p 'test_*.py' -v
PYTHONPATH=platform/shell python3 -m unittest discover -s platform/shell -p 'test_*.py' -v
PYTHONPATH=platform/update python3 -m unittest discover -s platform/update -p 'test_*.py' -v
make -C platform/linux-supervisor/native clean all
make -C platform/uefi-boot clean image
python3 -m unittest discover -s platform/uefi-boot/tests -p 'test_*.py' -v
python3 platform/sel4/sdf_preflight.py
