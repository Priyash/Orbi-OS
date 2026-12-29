CLANG ?= clang
LLD ?= ld.lld
OUT := build
.PHONY: all clean
all: $(OUT)/orbi-kernel.elf

$(OUT):
	mkdir -p $(OUT)

$(OUT)/entry.o: src/entry.S | $(OUT)
	$(CLANG) --target=x86_64-unknown-none-elf -ffreestanding -fno-stack-protector -fno-pic -fno-pie -mno-red-zone -Wall -Wextra -Werror -c $< -o $@

$(OUT)/orbi-kernel.elf: $(OUT)/entry.o linker.ld
	$(LLD) -nostdlib -static --build-id=none -T linker.ld -o $@ $(OUT)/entry.o

clean:
	rm -rf $(OUT)
