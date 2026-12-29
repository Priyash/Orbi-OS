#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
IMAGE="${ROOT}/build/orbi-uefi-x86_64.img"
CODE=""
VARS=""
for candidate in /usr/share/OVMF/OVMF_CODE.fd /usr/share/ovmf/OVMF_CODE.fd /usr/share/OVMF/OVMF_CODE_4M.fd; do
  if [[ -f "$candidate" ]]; then CODE="$candidate"; break; fi
done
for candidate in /usr/share/OVMF/OVMF_VARS.fd /usr/share/ovmf/OVMF_VARS.fd /usr/share/OVMF/OVMF_VARS_4M.fd; do
  if [[ -f "$candidate" ]]; then VARS="$candidate"; break; fi
done
if [[ -z "$CODE" || -z "$VARS" ]]; then
  echo "OVMF firmware CODE/VARS images not found" >&2
  exit 2
fi
if [[ ! -s "$IMAGE" ]]; then
  echo "UEFI image missing: $IMAGE" >&2
  exit 2
fi

tmp="$(mktemp -d)"
trap 'if [[ -n "${ORBI_SERIAL_LOG:-}" ]]; then cp "$tmp/serial.log" "$ORBI_SERIAL_LOG"; fi; rm -rf "$tmp"' EXIT
cp "$VARS" "$tmp/OVMF_VARS.fd"
set +e
timeout 20s qemu-system-x86_64 \
  -machine q35 -m 512 \
  -drive if=pflash,format=raw,readonly=on,file="$CODE" \
  -drive if=pflash,format=raw,file="$tmp/OVMF_VARS.fd" \
  -drive format=raw,file="$IMAGE" \
  -display none -serial stdio -monitor none -no-reboot -no-shutdown \
  >"$tmp/serial.log" 2>&1
status=$?
set -e
if [[ "$status" -ne 124 && "$status" -ne 0 ]]; then
  cat "$tmp/serial.log" >&2
  echo "QEMU exited unexpectedly: $status" >&2
  exit 1
fi
if ! grep -Fq "Firmware entry verified" "$tmp/serial.log"; then
  cat "$tmp/serial.log" >&2
  echo "UEFI application did not emit its firmware-entry marker" >&2
  exit 1
fi
if ! grep -Fq "ORBI_NATIVE_KERNEL_ENTRY_V1" "$tmp/serial.log"; then
  cat "$tmp/serial.log" >&2
  echo "Native kernel entry marker was not observed" >&2
  exit 1
fi
echo "QEMU/OVMF native kernel boot smoke test: PASS"
