.PHONY: all linux windows test clean

DIST_DIR := dist

all: linux windows

test:
	cargo test

linux:
	./build.sh linux

windows:
	./build.sh windows

clean:
	cargo clean
	rm -rf $(DIST_DIR)
