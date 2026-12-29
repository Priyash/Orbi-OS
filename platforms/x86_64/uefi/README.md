# Orbi x86_64 UEFI bootstrap image

`make image` builds a PE32+ UEFI application and a FAT12 removable-media image containing `EFI/BOOT/BOOTX64.EFI`.

This is a **UEFI boot-path proof**, not a bootable general-purpose OS kernel. The application confirms that firmware transferred control to Orbi and prints the current integration boundary. It does not replace firmware Secure Boot, verify a kernel, initialize page tables, start a scheduler, mount a filesystem, or launch user processes. Those are explicit follow-on gates. QEMU/OVMF boot validation is required before claiming hardware boot support.

Build prerequisites: clang with the x86_64 Windows COFF target and `lld-link`; Python 3. The FAT12 image is intended for UEFI removable-media testing.
