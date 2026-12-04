HOST_TARGET := $(shell rustc -vV | awk '/^host:/ { print $$2 }')

.PHONY: all package test lint clean

all: package

package:
	cargo run --manifest-path xtask/Cargo.toml --target $(HOST_TARGET) --release

test:
	cargo test --manifest-path xtask/Cargo.toml --target $(HOST_TARGET)
	cargo test -p mc1r1-shared --target $(HOST_TARGET)

# Address-law gate (ledger #779): load-table anchor regressions + citation lint
lint:
	python3 ../tools/ghidra/load_table.py test
	python3 ../tools/ghidra/cite_lint.py
	python3 ../tools/bl_callers.py selftest
	python3 ../tools/thunk_scan.py selftest
	python3 ../tools/mod_decl_lint.py test
	python3 ../tools/mod_decl_lint.py shared xtask

clean:
	cargo clean
	cargo clean --manifest-path xtask/Cargo.toml
