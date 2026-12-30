#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
KERNEL="$ROOT/platforms/aarch64/kernel/build/orbi-kernel-aarch64.elf"
EFI="$ROOT/platforms/aarch64/kernel/build/BOOTAA64-DEV.EFI"
WORK="$(mktemp -d)"
IMAGE="$WORK/orbi-aarch64-uefi.img"
LOG="$WORK/serial.log"
cleanup() { rm -rf "$WORK"; }
trap cleanup EXIT

for tool in qemu-system-aarch64 mkfs.vfat mmd mcopy timeout; do
  command -v "$tool" >/dev/null 2>&1 || { echo "missing required tool: $tool" >&2; exit 2; }
done
[[ -s "$KERNEL" && -s "$EFI" ]] || { echo "AArch64 kernel or EFI loader artifact missing" >&2; exit 2; }

CODE=""
VARS_TEMPLATE=""
for candidate in /usr/share/AAVMF/AAVMF_CODE.fd /usr/share/qemu-efi-aarch64/QEMU_EFI.fd /usr/share/edk2/aarch64/QEMU_EFI.fd; do
  if [[ -s "$candidate" ]]; then CODE="$candidate"; break; fi
done
for candidate in /usr/share/AAVMF/AAVMF_VARS.fd /usr/share/qemu-efi-aarch64/QEMU_VARS.fd /usr/share/edk2/aarch64/QEMU_VARS.fd; do
  if [[ -s "$candidate" ]]; then VARS_TEMPLATE="$candidate"; break; fi
done
[[ -n "$CODE" && -n "$VARS_TEMPLATE" ]] || { echo "AArch64 UEFI CODE/VARS firmware images not found" >&2; exit 2; }
VARS="$WORK/uefi-vars.fd"
cp "$VARS_TEMPLATE" "$VARS"

dd if=/dev/zero of="$IMAGE" bs=1M count=64 status=none
mkfs.vfat "$IMAGE" >/dev/null
mmd -i "$IMAGE" ::/EFI
mmd -i "$IMAGE" ::/EFI/BOOT
mmd -i "$IMAGE" ::/EFI/ORBI
mcopy -i "$IMAGE" "$EFI" ::/EFI/BOOT/BOOTAA64.EFI
mcopy -i "$IMAGE" "$KERNEL" ::/EFI/ORBI/KERNEL.ELF

set +e
timeout 25s qemu-system-aarch64 \
  -machine virt -cpu cortex-a57 -m 1024 \
  -bios "$CODE" \
  -drive if=virtio,format=raw,file="$IMAGE" \
  -display none -monitor none -serial "file:$LOG" -no-reboot
QEMU_STATUS=$?
set -e

if ! grep -Fq "ELF validated; transfer disabled pending MMU handoff." "$LOG"; then
  echo "AArch64 UEFI firmware did not reach the expected kernel validation point (qemu status $QEMU_STATUS)." >&2
  cat "$LOG" >&2 || true
  exit 1
fi
echo "AArch64 QEMU/UEFI removable-media and kernel-validation smoke test: PASS"
