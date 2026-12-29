CC ?= cc
CFLAGS ?= -O2 -pipe -Wall -Wextra -Werror -D_FORTIFY_SOURCE=2 -fstack-protector-strong
LDFLAGS ?= -Wl,-z,relro,-z,now

all: orbi-clone3-launcher

orbi-clone3-launcher: orbi-clone3-launcher.c
	$(CC) $(CFLAGS) $< -o $@ $(LDFLAGS)

clean:
	rm -f orbi-clone3-launcher
.PHONY: all clean
