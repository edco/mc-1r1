HOST_TARGET := $(shell rustc -vV | awk '/^host:/ { print $$2 }')

.PHONY: all package validate-dist test lint refresh-census promote-gate progress dsp-artifacts clean

all: package

package:
	cargo run --manifest-path xtask/Cargo.toml --target $(HOST_TARGET) --release

validate-dist:
	cargo run --manifest-path xtask/Cargo.toml --target $(HOST_TARGET) --release -- validate-dist

test:
	cargo test --manifest-path xtask/Cargo.toml --target $(HOST_TARGET)
	cargo test -p mc1r1-shared --target $(HOST_TARGET)
	cargo test -p mc1r1-dsp-model --target $(HOST_TARGET)
	python3 tools/test_probe_lib.py

# Module-declaration lint + Python tool static lint
lint:
	python3 tools/mod_decl_lint.py test
	python3 tools/mod_decl_lint.py shared xtask
	python3 tools/py_tool_lint.py

refresh-census:
	python3 tools/refresh_corpus.py

promote-gate:
	python3 tools/promote_gate.py

progress:
	python3 tools/progress_report.py

dsp-artifacts:
	python3 tools/build_dsp_artifacts.py

clean:
	cargo clean
	cargo clean --manifest-path xtask/Cargo.toml
