.PHONY: all linux windows test clean install-user install-system uninstall-user uninstall-system

DIST_DIR := dist

all: linux windows

test:
	cargo test

linux:
	./build.sh linux

windows:
	./build.sh windows

install-user:
	./install.sh --user

install-system:
	sudo ./install.sh --system

uninstall-user:
	./install.sh --uninstall --user

uninstall-system:
	sudo ./install.sh --uninstall --system

clean:
	cargo clean
	rm -rf $(DIST_DIR)
