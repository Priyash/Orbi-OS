CLANG ?= clang
LLD ?= ld.lld
LLD_LINK ?= lld-link
HOST_CC ?= clang
OUT := build
X86_UEFI := ../../x86_64/uefi
CARGO ?= cargo
RUSTUP ?= rustup
.PHONY: all host-test clean uefi
all: $(OUT)/orbi-kernel-aarch64.elf uefi
uefi: $(OUT)/BOOTAA64-DEV.EFI $(OUT)/BOOTAA64-SECURE-CHECK.EFI
$(OUT)/bootaa64.obj: ../uefi/src/bootaa64.c src/kernel_image.h src/boot_handoff.h src/memory_map.h $(X86_UEFI)/src/kernel_manifest.h $(X86_UEFI)/src/kernel_trust_store.h $(X86_UEFI)/src/sha256.h $(X86_UEFI)/crypto/include/orbi_ed25519.h | $(OUT)
	$(CLANG) --target=aarch64-pc-windows-msvc -ffreestanding -fshort-wchar -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -DORBI_AARCH64_DEV_UNSIGNED_BOOT=1 -DORBI_AARCH64_IDENTITY_MAP_HANDOFF=0 -c $< -o $@
$(OUT)/bootaa64_secure.obj: ../uefi/src/bootaa64.c src/kernel_image.h src/boot_handoff.h src/memory_map.h $(X86_UEFI)/src/kernel_manifest.h $(X86_UEFI)/src/kernel_trust_store.h $(X86_UEFI)/src/sha256.h $(X86_UEFI)/crypto/include/orbi_ed25519.h | $(OUT)
	$(CLANG) --target=aarch64-pc-windows-msvc -ffreestanding -fshort-wchar -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -DORBI_AARCH64_DEV_UNSIGNED_BOOT=0 -DORBI_AARCH64_IDENTITY_MAP_HANDOFF=0 -c $< -o $@
$(OUT)/kernel_image_uefi.obj: src/kernel_image.c src/kernel_image.h | $(OUT)
	$(CLANG) --target=aarch64-pc-windows-msvc -ffreestanding -fshort-wchar -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -c $< -o $@
$(OUT)/memory_map_uefi.obj: src/memory_map.c src/memory_map.h | $(OUT)
	$(CLANG) --target=aarch64-pc-windows-msvc -ffreestanding -fshort-wchar -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -c $< -o $@
# The wire-format parser, trust-store policy, SHA-256 and strict Ed25519
# verifier are shared with x86_64. The AArch64 loader authenticates the
# architecture-bound manifest before any PT_LOAD allocation. Rollback/TPM
# authorization and the MMU handoff remain fail-closed release gates.
$(OUT)/kernel_manifest_uefi.obj: $(X86_UEFI)/src/kernel_manifest.c $(X86_UEFI)/src/kernel_manifest.h | $(OUT)
	$(CLANG) --target=aarch64-pc-windows-msvc -ffreestanding -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -I$(X86_UEFI)/src -c $< -o $@
$(OUT)/kernel_trust_store_uefi.obj: $(X86_UEFI)/src/kernel_trust_store.c $(X86_UEFI)/src/kernel_trust_store.h $(X86_UEFI)/src/sha256.h | $(OUT)
	$(CLANG) --target=aarch64-pc-windows-msvc -ffreestanding -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -I$(X86_UEFI)/src -c $< -o $@
$(OUT)/sha256_uefi.obj: $(X86_UEFI)/src/sha256.c $(X86_UEFI)/src/sha256.h | $(OUT)
	$(CLANG) --target=aarch64-pc-windows-msvc -ffreestanding -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -I$(X86_UEFI)/src -c $< -o $@
$(OUT)/orbi_uefi_crypto.lib: | $(OUT)
	$(RUSTUP) target add aarch64-unknown-uefi
	RUSTFLAGS='--cfg curve25519_dalek_backend="serial"' CARGO_PROFILE_RELEASE_OPT_LEVEL=2 CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 $(CARGO) build --manifest-path ../../../core/Cargo.toml -p orbi-uefi-crypto --release --target aarch64-unknown-uefi
	@lib="$$(find ../../../core/target/aarch64-unknown-uefi/release -type f \( -name 'liborbi_uefi_crypto*.a' -o -name 'orbi_uefi_crypto*.lib' \) -print -quit)"; test -n "$$lib"; cp "$$lib" $@
$(OUT)/BOOTAA64-SECURE-CHECK.EFI: $(OUT)/bootaa64_secure.obj $(OUT)/kernel_image_uefi.obj $(OUT)/memory_map_uefi.obj $(OUT)/kernel_manifest_uefi.obj $(OUT)/kernel_trust_store_uefi.obj $(OUT)/sha256_uefi.obj $(OUT)/orbi_uefi_crypto.lib
	$(LLD_LINK) /subsystem:efi_application /entry:efi_main /nodefaultlib /machine:arm64 /out:$@ $^
$(OUT)/BOOTAA64-DEV.EFI: $(OUT)/bootaa64.obj $(OUT)/kernel_image_uefi.obj $(OUT)/memory_map_uefi.obj $(OUT)/kernel_manifest_uefi.obj $(OUT)/kernel_trust_store_uefi.obj $(OUT)/sha256_uefi.obj $(OUT)/orbi_uefi_crypto.lib
	$(LLD_LINK) /subsystem:efi_application /entry:efi_main /nodefaultlib /machine:arm64 /out:$@ $^
$(OUT):
	mkdir -p $(OUT)
$(OUT)/entry.o: src/entry.S | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -c $< -o $@
$(OUT)/exception_vectors.o: src/exception_vectors.S | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -c $< -o $@
$(OUT)/exceptions.o: src/exceptions.c src/exceptions.h | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -c $< -o $@
$(OUT)/boot_handoff.o: src/boot_handoff.c src/boot_handoff.h | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -c $< -o $@
$(OUT)/dtb.o: src/dtb.c src/dtb.h | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -c $< -o $@
$(OUT)/memory_map.o: src/memory_map.c src/memory_map.h | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -c $< -o $@
$(OUT)/kernel_image.o: src/kernel_image.c src/kernel_image.h | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -c $< -o $@
$(OUT)/mmu.o: src/mmu.c src/mmu.h | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -c $< -o $@
$(OUT)/mmu_enable.o: src/mmu_enable.S | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -c $< -o $@
$(OUT)/psci.o: src/psci.c src/psci.h | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -c $< -o $@
$(OUT)/timer.o: src/timer.c src/timer.h | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -c $< -o $@
$(OUT)/gicv3.o: src/gicv3.c src/gicv3.h | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -c $< -o $@
$(OUT)/physical_allocator.o: src/physical_allocator.c src/physical_allocator.h src/memory_map.h | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -c $< -o $@
$(OUT)/vm_backend.o: src/vm_backend.c src/vm_backend.h src/mmu.h src/physical_allocator.h ../../common/kernel/vm_mapping.h | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -I../../common/kernel -c $< -o $@
$(OUT)/vm_space.o: ../../common/kernel/vm_space.c ../../common/kernel/vm_space.h | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -I../../common/kernel -c $< -o $@
$(OUT)/vm_mapping.o: ../../common/kernel/vm_mapping.c ../../common/kernel/vm_mapping.h ../../common/kernel/vm_space.h | $(OUT)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -Wall -Wextra -Werror -I../../common/kernel -c $< -o $@
$(OUT)/orbi-kernel-aarch64.elf: $(OUT)/vm_backend.o $(OUT)/vm_space.o $(OUT)/vm_mapping.o $(OUT)/entry.o $(OUT)/exception_vectors.o $(OUT)/exceptions.o $(OUT)/boot_handoff.o $(OUT)/dtb.o $(OUT)/memory_map.o $(OUT)/kernel_image.o $(OUT)/mmu.o $(OUT)/mmu_enable.o $(OUT)/physical_allocator.o $(OUT)/psci.o $(OUT)/timer.o $(OUT)/gicv3.o linker.ld
	$(LLD) -m aarch64elf -nostdlib -static --build-id=none -T linker.ld -o $@ $(OUT)/vm_backend.o $(OUT)/vm_space.o $(OUT)/vm_mapping.o $(OUT)/entry.o $(OUT)/exception_vectors.o $(OUT)/exceptions.o $(OUT)/boot_handoff.o $(OUT)/dtb.o $(OUT)/memory_map.o $(OUT)/kernel_image.o $(OUT)/mmu.o $(OUT)/mmu_enable.o $(OUT)/physical_allocator.o $(OUT)/psci.o $(OUT)/timer.o $(OUT)/gicv3.o
host-test: | $(OUT)
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror -I../../common/kernel ../../common/kernel/tests/test_arch_contract.c -o $(OUT)/test-arch-contract
	$(OUT)/test-arch-contract
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror -I../../common/kernel ../../common/kernel/tests/test_cpu_local.c -o $(OUT)/test-cpu-local
	$(OUT)/test-cpu-local
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror -I../../common/kernel ../../common/kernel/vm_space.c ../../common/kernel/vm_mapping.c ../../common/kernel/tests/test_vm_space.c -o $(OUT)/test-vm-space
	$(OUT)/test-vm-space
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror -I../../common/kernel ../../common/kernel/vm_space.c ../../common/kernel/vm_mapping.c ../../common/kernel/tests/test_vm_mapping.c -o $(OUT)/test-vm-mapping
	$(OUT)/test-vm-mapping
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror -I../../common/kernel ../../common/kernel/tests/test_atomic.c -o $(OUT)/test-atomic
	$(OUT)/test-atomic
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror -I../../common/kernel ../../common/kernel/physical_pages.c ../../common/kernel/tests/test_physical_pages.c -o $(OUT)/test-physical-pages
	$(OUT)/test-physical-pages
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror src/boot_handoff.c tests/test_boot_handoff.c -o $(OUT)/test-boot-handoff
	$(OUT)/test-boot-handoff
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror src/dtb.c tests/test_dtb.c -o $(OUT)/test-dtb
	$(OUT)/test-dtb
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror src/memory_map.c tests/test_memory_map.c -o $(OUT)/test-memory-map
	$(OUT)/test-memory-map
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror src/kernel_image.c tests/test_kernel_image.c -o $(OUT)/test-kernel-image
	$(OUT)/test-kernel-image
	$(HOST_CC) -I$(X86_UEFI)/src -std=c11 -O2 -Wall -Wextra -Werror $(X86_UEFI)/src/kernel_manifest.c $(X86_UEFI)/tests/test_kernel_manifest.c -o $(OUT)/test-kernel-manifest
	$(OUT)/test-kernel-manifest
	$(HOST_CC) -I$(X86_UEFI)/src -std=c11 -O2 -Wall -Wextra -Werror $(X86_UEFI)/src/sha256.c $(X86_UEFI)/src/kernel_trust_store.c $(X86_UEFI)/tests/test_kernel_trust_store.c -o $(OUT)/test-kernel-trust-store
	$(OUT)/test-kernel-trust-store
	python3 tests/test_uefi_auth_source.py
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror src/memory_map.c src/physical_allocator.c src/mmu.c tests/test_mmu.c -o $(OUT)/test-mmu
	$(OUT)/test-mmu
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror -I../../common/kernel -Isrc ../../common/kernel/vm_space.c ../../common/kernel/vm_mapping.c src/memory_map.c src/physical_allocator.c src/mmu.c src/vm_backend.c tests/test_vm_backend.c -o $(OUT)/test-vm-backend
	$(OUT)/test-vm-backend
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror src/memory_map.c src/physical_allocator.c tests/test_physical_allocator.c -o $(OUT)/test-physical-allocator
	$(OUT)/test-physical-allocator
	$(HOST_CC) -Isrc -std=c11 -O2 -Wall -Wextra -Werror src/psci.c tests/test_psci.c -o $(OUT)/test-psci
	$(OUT)/test-psci
	$(HOST_CC) -Isrc -std=c11 -O2 -Wall -Wextra -Werror src/timer.c tests/test_timer.c -o $(OUT)/test-timer
	$(OUT)/test-timer
	$(HOST_CC) -Isrc -std=c11 -O2 -Wall -Wextra -Werror src/gicv3.c tests/test_gicv3.c -o $(OUT)/test-gicv3
	$(OUT)/test-gicv3
	python3 tests/test_mmu_activation.py
	python3 tests/test_authenticated_loader.py
	python3 tests/test_mmu_tlb_source.py
	python3 tests/test_entry_contract.py
	python3 tests/test_exception_frame.py
clean:
	rm -rf $(OUT)
