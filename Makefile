# Thin wrapper over scripts/; the scripts are the source of truth.
.PHONY: check quick full fmt clippy test test-quick wasm size bun-native bun-web bun-quick tools perf web-reference verify miri kani list

check:      ; scripts/check.sh
quick:      ; scripts/check.sh quick
full:       ; scripts/check.sh full
fmt:        ; cargo fmt
clippy:     ; scripts/check.sh clippy
test:       ; scripts/check.sh full
test-quick: ; scripts/check.sh quick
wasm:       ; scripts/check.sh wasm-bindgen
size:       ; bash scripts/release-wasm.sh
bun-native: ; scripts/check.sh bun-native
bun-web:    ; scripts/check.sh bun-web
bun-quick:  ; scripts/check.sh bun-quick
tools:      ; scripts/install-tools.sh
perf:       ; scripts/perf.sh
# The browser runs in headless Chrome on WebGPU (scripts/gate/commands.sh WEB_GROUPS); needs Chrome.
# Path-aware like the lanes: skipped when its inputs did not change (scripts/check.sh --all web-reference runs it).
web-reference: ; scripts/check.sh web-reference
verify:     ; scripts/verify.sh
miri:       ; scripts/check.sh miri
kani:       ; scripts/check.sh kani
list:       ; scripts/check.sh --list
