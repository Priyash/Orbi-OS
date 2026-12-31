CLANG ?= clang
LLD ?= ld.lld
OUT := build
.PHONY: all clean host-test
all: $(OUT)/orbi-kernel.elf

$(OUT):
	mkdir -p $(OUT)

$(OUT)/entry.o: src/entry.S | $(OUT)
	$(CLANG) --target=x86_64-unknown-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -mno-red-zone -Wall -Wextra -Werror -c $< -o $@

$(OUT)/boot_handoff.o: src/boot_handoff.c | $(OUT)
	$(CLANG) --target=x86_64-unknown-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -mno-red-zone -Wall -Wextra -Werror -c $< -o $@

$(OUT)/orbi-kernel.elf: $(OUT)/entry.o $(OUT)/boot_handoff.o linker.ld
	$(LLD) -nostdlib -static --build-id=none -T linker.ld -o $@ $(OUT)/entry.o $(OUT)/boot_handoff.o

host-test: | $(OUT)
	$(CLANG) -std=c11 -O2 -Wall -Wextra -Werror -I../../common/kernel ../../common/kernel/tests/test_arch_contract.c -o $(OUT)/test-arch-contract
	$(OUT)/test-arch-contract
	$(CLANG) -std=c11 -O2 -Wall -Wextra -Werror -I../../common/kernel ../../common/kernel/tests/test_cpu_local.c -o $(OUT)/test-cpu-local
	$(OUT)/test-cpu-local
	$(CLANG) -std=c11 -O2 -Wall -Wextra -Werror -I../../common/kernel ../../common/kernel/vm_space.c ../../common/kernel/vm_mapping.c ../../common/kernel/tests/test_vm_space.c -o $(OUT)/test-vm-space
	$(OUT)/test-vm-space
	$(CLANG) -std=c11 -O2 -Wall -Wextra -Werror -I../../common/kernel ../../common/kernel/vm_space.c ../../common/kernel/vm_mapping.c ../../common/kernel/tests/test_vm_mapping.c -o $(OUT)/test-vm-mapping
	$(OUT)/test-vm-mapping
	$(CLANG) -std=c11 -O2 -Wall -Wextra -Werror -I../../common/kernel ../../common/kernel/tests/test_atomic.c -o $(OUT)/test-atomic
	$(OUT)/test-atomic
	$(CLANG) -std=c11 -O2 -Wall -Wextra -Werror -I../../common/kernel ../../common/kernel/physical_pages.c ../../common/kernel/tests/test_physical_pages.c -o $(OUT)/test-physical-pages
	$(OUT)/test-physical-pages
	$(CLANG) -std=c11 -O2 -Wall -Wextra -Werror src/boot_handoff.c tests/test_boot_handoff.c -o $(OUT)/test-boot-handoff
	$(OUT)/test-boot-handoff

clean:
	rm -rf $(OUT)
