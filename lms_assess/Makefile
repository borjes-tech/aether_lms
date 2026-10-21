.DEFAULT_GOAL := build

build:
	cargo build -j 2 --offline --release --target wasm32-unknown-unknown
	mkdir -p out
	cp target/wasm32-unknown-unknown/release/lms_assess.wasm out/plugin.wasm

clean:
	cargo clean
	rm -rf out

.PHONY: build clean
