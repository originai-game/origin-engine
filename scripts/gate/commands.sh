# shellcheck shell=bash
# Build and validation commands, dispatched by step.sh.

step_clippy() {
  if [ "${FORCE_ALL:-0}" != 1 ] && og_unchanged clippy Cargo.toml Cargo.lock rust-toolchain.toml crates tests third_party; then
    SKIP_NOTE="unchanged Rust inputs"
    echo "SKIPPED clippy: $SKIP_NOTE"
    return $SKIP
  fi
  cargo clippy --locked --workspace --all-targets -- -D warnings -D clippy::undocumented_unsafe_blocks
}

# wasm_build VARIANT FEATURES CRATE...: builds scripts/wasm-crates.txt crates
# for wasm32 and copies each produced .wasm to $OG_WASM_OUT/raw/<name>[-VARIANT].wasm,
# listed in built.txt (cargo keeps one uplifted file per crate, so a second
# feature variant would overwrite the first). Artifacts come from cargo's
# JSON messages, so a fresh (not relinked) cdylib still counts and a stale
# file never does. Non-lanes variants share the wasm32 target directory so
# dependencies compile once; lanes* variants build through scripts/wasm-lanes.sh
# in target/wasm-mt (wasm atomics, std rebuilt).
# A FEATURES starting with `-` builds without the default features
# (`-og-host-web/publish`).
wasm_build() {
  local variant="$1" features="$2"; shift 2
  local build_env
  build_env="$(bun "$OG_ROOT/scripts/build-env.ts" wasm)" || return 1
  eval "$build_env"
  local args=() c f name dest cargo=(cargo build --target "$WASM_TRIPLE")
  for c in "$@"; do args+=(-p "$c"); done
  case "$features" in -*) args+=(--no-default-features); features="${features#-}" ;; esac
  [ -z "$features" ] || args+=(--features "$features")
  # Every variant but lanes builds into the one wasm32 target directory:
  # cargo keys each unit by its feature set, so the 3D and 2D variants
  # coexist there and share every dependency (one wgpu, one naga, one
  # og-render) instead of compiling them once per variant in a directory
  # of their own; only the final .wasm is copied out under the variant's
  # name right after each build. The lanes variants need their own flags
  # and a rebuilt std, so they keep scripts/wasm-lanes.sh's directory, where
  # the 3D and 2D lanes modules share std and every dependency the same way.
  case "$variant" in
    lanes*) cargo=("$OG_ROOT/scripts/wasm-lanes.sh") ;;
    *) ;;
  esac
  "${cargo[@]}" --profile "${OG_WASM_PROFILE:-$WASM_PROFILE_DEFAULT}" "${args[@]}" --lib \
      --message-format=json-render-diagnostics > "$OG_WASM_OUT/cargo${variant:+-$variant}.json" || return 1
  mkdir -p "$OG_WASM_OUT/raw"
  for f in $(grep '"reason":"compiler-artifact"' "$OG_WASM_OUT/cargo${variant:+-$variant}.json" \
      | grep -o '"[^"]*\.wasm"' | tr -d '"'); do
    name="$(basename "$f" .wasm)"
    dest="$OG_WASM_OUT/raw/$name${variant:+-$variant}.wasm"
    cp "$f" "$dest" || return 1
    printf '%s\n' "$dest" >> "$OG_WASM_OUT/built-${variant:-dev}.txt"
  done
  return 0
}

# outputs_exist LIST: LIST names at least one file and every one it names exists.
outputs_exist() {
  local f
  [ -s "$1" ] || return 1
  while IFS= read -r f; do [ -f "$f" ] || return 1; done < "$1"
}

# Output lists are written last: interrupted builds never pass a consumer.
# Functional checks and release size checks read bindgen's output in dev.
wasm_missing() {
  local f list
  for list in "$OG_WASM_OUT/dev-all.txt" "$OG_WASM_OUT/dev.txt"; do
    if [ ! -s "$list" ]; then
      printf '%s\n' "$list ($([ -f "$list" ] && echo empty || echo absent))"
      return 0
    fi
    while IFS= read -r f; do
      [ -f "$f" ] || { printf '%s\n' "$f (named in $list)"; return 0; }
    done < "$list"
  done
}

# require_wasm STEP: fails STEP, naming the missing file, unless the wasm's
# outputs are complete. Never a smaller run that passes: an interrupted wasm
# build once left bun-functional testing only knowledge and create, and it
# reported PASS (2026-11-02).
require_wasm() {
  local missing
  missing="$(wasm_missing)"
  [ -n "$missing" ] || return 0
  og_err "$1: the web module is incomplete: no $missing; scripts/check.sh --only wasm-bindgen builds development wasm; scripts/release-wasm.sh prepares shipping wasm"
  return 1
}

# The crates that compile only for wasm32 type-checked there on one unified
# wasm-test profile (sharing a single wasm32 target graph with wasm-build).
step_wasm_check() {
  skip_unchanged wasm-check "wasm-check" "$(bun scripts/gate/inputs.ts crates og-tests-web og-host-web og-render)" && return $SKIP
  local profile="${OG_WASM_PROFILE:-$WASM_PROFILE_DEFAULT}" build_env
  build_env="$(bun "$OG_ROOT/scripts/build-env.ts" wasm)" || return 1
  eval "$build_env"
  case " ${OG_GATE_STEPS:-} " in
    *' wasm-build '*)
      og_say "wasm check: og-tests-web ($WASM_TRIPLE, profile $profile; og-render checked by wasm-build)"
      cargo check --locked --profile "$profile" --target "$WASM_TRIPLE" -p og-tests-web --lib || return 1 ;;
    *)
      og_say "wasm check: og-render + og-tests-web ($WASM_TRIPLE, profile $profile)"
      cargo check --locked --profile "$profile" --target "$WASM_TRIPLE" -p og-render -p og-tests-web --lib || return 1 ;;
  esac
  if rustup target list --installed 2>/dev/null | grep -qx wasm32-wasip1; then
    og_say "wasm check: og-video-wasm (wasm32-wasip1, profile $profile)"
    cargo check --locked --profile "$profile" --target wasm32-wasip1 -p og-video-wasm --lib || return 1
  fi
}

# The feature sets a release ships (scripts/wasm-crates.txt: each `publish`
# crate, by its `variant` lines when it has them), type-checked for wasm32.
# Clippy checks the workspace's default features alone, so code a published
# game leaves out (`#[cfg(not(feature = "publish"))]`) and still calls would
# otherwise first fail at release packing. The lanes variants have the same
# features under other flags (scripts/wasm-lanes.sh) and are wasm-build's.
step_publish_check() {
  local crates c v vname vfeat profile="${OG_WASM_PROFILE:-$WASM_PROFILE_DEFAULT}" build_env
  crates="$(og_wasm_publish_crates | og_words)"
  [ -n "$crates" ] || { og_err "publish-check: scripts/wasm-crates.txt names no publish crate"; return 1; }
  # shellcheck disable=SC2086
  skip_unchanged publish-check "publish-check" "$(bun scripts/gate/inputs.ts crates $crates)" && return $SKIP
  build_env="$(bun "$OG_ROOT/scripts/build-env.ts" wasm)" || return 1
  eval "$build_env"
  for c in $crates; do
    v="$(og_wasm_variants "$c")"
    if [ -z "$v" ]; then
      og_say "publish check: $c (--features $c/publish; $WASM_TRIPLE, profile $profile)"
      cargo check --locked --profile "$profile" --target "$WASM_TRIPLE" -p "$c" --features "$c/publish" --lib || return 1
      continue
    fi
    while read -r vname vfeat; do
      og_say "publish check $vname: $c (--no-default-features --features $vfeat; $WASM_TRIPLE, profile $profile)"
      cargo check --locked --profile "$profile" --target "$WASM_TRIPLE" -p "$c" --no-default-features \
          --features "$(printf '%s' "$vfeat" | tr ',' '\n' | sed "s|^|$c/|" | paste -sd, -)" --lib || return 1
    done <<EOF_VARIANTS
$v
EOF_VARIANTS
  done
}

# OG_WASM_VARIANTS picks the modules beside the development one, which every
# build makes: `all` (the default: release packing, release-wasm.sh, and a
# gate run with the browser step) adds every publish and lanes variant;
# `reference` (web-reference alone) only the 3D publish pair its panic check
# loads; `dev` (standalone bun-web) none.
step_wasm_build() {
  local variants="${OG_WASM_VARIANTS:-all}"
  case "$variants" in all|reference|dev) ;; *) og_err "OG_WASM_VARIANTS must be all, reference or dev, not '$variants'"; return 1 ;; esac
  if outputs_exist "$OG_WASM_OUT/built.txt" \
      && [ "$(cat "$OG_WASM_OUT/profile" 2>/dev/null)" = "${OG_WASM_PROFILE:-$WASM_PROFILE_DEFAULT}" ] \
      && [ "$(cat "$OG_WASM_OUT/variants" 2>/dev/null)" = "$variants" ] \
      && skip_unchanged wasm-build "wasm-build (reusing $OG_WASM_OUT/raw)" "$(rule_wasm)"; then
    return $SKIP
  fi
  rm -rf "$OG_WASM_OUT"; mkdir -p "$OG_WASM_OUT"; : > "$OG_WASM_OUT/built.txt"
  printf '%s\n' "${OG_WASM_PROFILE:-$WASM_PROFILE_DEFAULT}" > "$OG_WASM_OUT/profile"
  printf '%s\n' "$variants" > "$OG_WASM_OUT/variants"
  if ! rustup target list --installed 2>/dev/null | grep -qx "$WASM_TRIPLE"; then
    og_err "rust target $WASM_TRIPLE is not installed (rust-toolchain.toml lists it; run 'rustup target add $WASM_TRIPLE')"
    return 1
  fi
  local required pending c groups=1 build_env
  required="$(og_wasm_crates required)"
  pending="$(og_wasm_crates pending)"
  if [ -z "$required$pending" ]; then
    og_say "scripts/wasm-crates.txt lists no crate; nothing to build"
    return 0
  fi
  build_env="$(bun "$OG_ROOT/scripts/build-env.ts" wasm)" || return 1
  eval "$build_env"
  if [ "$variants" != dev ] && [ -n "$(og_wasm_lanes_crates)" ] && [ "$CARGO_BUILD_JOBS" -ge 2 ]; then groups=2; fi
  (
  build_env="$(bun "$OG_ROOT/scripts/build-env.ts" wasm "$groups")" || exit 1
  eval "$build_env"
  if [ -n "$required" ]; then
    og_say "required: $(printf '%s\n' "$required" | og_words)"
    # shellcheck disable=SC2086
    wasm_build "" "" $required || return 1
  fi
  [ "$variants" != dev ] || exit 0
  local v vname vfeat
  for c in $(og_wasm_publish_crates); do
    v="$(og_wasm_variants "$c")"
    if [ -z "$v" ]; then
      og_say "publish variant: $c (--features $c/publish)"
      wasm_build publish "$c/publish" "$c" || return 1
      continue
    fi
    while read -r vname vfeat; do
      og_say "publish variant $vname: $c (--no-default-features --features $vfeat)"
      wasm_build "$vname" "-$(printf '%s' "$vfeat" | tr ',' '\n' | sed "s|^|$c/|" | paste -sd, -)" "$c" || return 1
    done <<EOF_VARIANTS
$v
EOF_VARIANTS
  done
  ) > "$OG_WASM_OUT/normal.log" 2>&1 &
  local normal_pid=$!
  # Independent target graphs can overlap only when the memory budget admits
  # two compiler groups. Each gets a share of the same Cargo job budget.
  if [ "$groups" = 1 ]; then wait "$normal_pid" || { cat "$OG_WASM_OUT/normal.log"; return 1; }; fi
  (
  build_env="$(bun "$OG_ROOT/scripts/build-env.ts" wasm "$groups")" || exit 1
  eval "$build_env"
  [ "$variants" != dev ] || exit 0
  for c in $(og_wasm_lanes_crates); do
    v="$(og_wasm_lanes_variants "$c")"
    if [ -z "$v" ]; then
      og_say "lanes variant: $c (--features $c/publish, wasm atomics: scripts/wasm-lanes.sh)"
      wasm_build lanes "$c/publish" "$c" || return 1
      continue
    fi
    # The lanes modules (scripts/wasm-crates.txt `lanes`).
    while read -r vname vfeat; do
      og_say "lanes variant $vname: $c (--no-default-features --features $vfeat, wasm atomics: scripts/wasm-lanes.sh)"
      wasm_build "$vname" "-$(printf '%s' "$vfeat" | tr ',' '\n' | sed "s|^|$c/|" | paste -sd, -)" "$c" || return 1
    done <<EOF_LANES
$v
EOF_LANES
  done
  ) > "$OG_WASM_OUT/lanes.log" 2>&1 &
  local lanes_pid=$! failed=0
  if [ "$groups" != 1 ]; then wait "$normal_pid" || failed=1; fi
  wait "$lanes_pid" || failed=1
  cat "$OG_WASM_OUT/normal.log" "$OG_WASM_OUT/lanes.log"
  [ "$failed" = 0 ] || return 1
  for c in $pending; do
    og_say "pending: $c"
    if wasm_build "" "" "$c"; then
      og_say "NOTE: $c now builds for $WASM_TRIPLE; mark it 'required' in scripts/wasm-crates.txt"
    else
      og_say "WARN: $c does not build for $WASM_TRIPLE yet (pending in scripts/wasm-crates.txt); tolerated"
    fi
  done
  cat "$OG_WASM_OUT"/built-*.txt | sort -u > "$OG_WASM_OUT/built.txt" || return 1
  if [ ! -s "$OG_WASM_OUT/built.txt" ]; then
    og_say "built as rlib only: no listed crate has crate-type cdylib yet, so no .wasm artifact"
  else
    sed 's/^/artifact: /' "$OG_WASM_OUT/built.txt"
  fi
}

wasm_product() {
  local kind="$1" variant="$2" source="$3" out="$4" start="$SECONDS" rc
  shift 4
  if [ "${OG_WASM_PRODUCT_CACHE:-1}" = 1 ] && [ -n "${GATE_LOGS:-}" ] && [ "${OG_GATE:-}" = 1 ]; then
    bun "$OG_ROOT/scripts/gate/wasm-products.ts" "$kind" "$variant" "$source" "$out" "$@"; rc=$?
  else
    "$@"; rc=$?
  fi
  og_say "wasm-product: $kind $variant $((SECONDS - start))s exit=$rc"
  return "$rc"
}

# Bind once per variant; the same bytes go to tests, packaging and size checks.
wasm_bindgen_one() {
  local raw="$1" name="$2" out=origin-engine dir
  case "$name" in *-lanes*) out=origin-engine-lanes ;; esac
  check_bindgen_lock || return 1
  local dir="$OG_WASM_OUT/bindgen/$name"
  rm -rf "$dir"
  wasm_product bindgen "$name" "$raw" "$dir" \
    wasm-bindgen --target web --out-dir "$dir" --out-name "$out" "$raw" || return 1
  # Keep the named bindgen output for symbolication; measure and run the player bytes.
  case "$name" in
    *-publish|*-lanes) bun "$OG_ROOT/packages/engine/scripts/wasm-symbols.ts" --strip "$dir/${out}_bg.wasm" "$OG_WASM_OUT/dev/$name.wasm" ;;
    *) cp "$dir/${out}_bg.wasm" "$OG_WASM_OUT/dev/$name.wasm" ;;
  esac
}

step_wasm_bindgen() {
  local raw name
  [ -s "$OG_WASM_OUT/built.txt" ] || { og_err "no built wasm modules"; return 1; }
  mkdir -p "$OG_WASM_OUT/dev"
  rm -f "$OG_WASM_OUT/dev-all.txt" "$OG_WASM_OUT/dev.txt" "$OG_WASM_OUT/stamp"
  : > "$OG_WASM_OUT/dev-all.txt.part"
  while IFS= read -r raw; do
    name="$(basename "$raw" .wasm)"
    if grep -q '__wbindgen_placeholder__' "$raw"; then
      wasm_bindgen_one "$raw" "$name" || return 1
    else
      cp "$raw" "$OG_WASM_OUT/dev/$name.wasm" || return 1
    fi
    printf '%s\n' "$OG_WASM_OUT/dev/$name.wasm" >> "$OG_WASM_OUT/dev-all.txt.part"
  done < "$OG_WASM_OUT/built.txt"
  grep -E -- '-(publish|lanes)[a-z0-9]*\.wasm$' "$OG_WASM_OUT/dev-all.txt.part" > "$OG_WASM_OUT/dev.txt.part" || cp "$OG_WASM_OUT/dev-all.txt.part" "$OG_WASM_OUT/dev.txt.part"
  mv -f "$OG_WASM_OUT/dev.txt.part" "$OG_WASM_OUT/dev.txt"
  mv -f "$OG_WASM_OUT/dev-all.txt.part" "$OG_WASM_OUT/dev-all.txt"
  wasm_stamp
}

# wasm_inputs: "input PATH TREE" for each of the wasm's inputs (rule_wasm),
# TREE its git object in this working tree (untracked files included), or
# "none". Equal lines on two machines: the same wasm.
wasm_inputs() {
  local p
  for p in $(rule_wasm); do
    printf 'input %s %s\n' "$p" "$(git -C "$OG_ROOT" rev-parse -q --verify "$OG_GATE_TREE:$p" 2>/dev/null || echo none)"
  done
}

# wasm_stamp: $OG_WASM_OUT/stamp, what the wasm there was built from: the
# commit, the profile and wasm_inputs. Without a git tree, none.
wasm_stamp() {
  [ -n "${OG_GATE_TREE:-}" ] || return 0
  {
    printf 'commit %s\n' "$(git -C "$OG_ROOT" rev-parse HEAD)"
    printf 'profile %s\n' "$(cat "$OG_WASM_OUT/profile" 2>/dev/null || echo unknown)"
    wasm_inputs
  } > "$OG_WASM_OUT/stamp"
}

step_size_gate() {
  require_wasm size-gate || return 1
  "$OG_ROOT/scripts/size-gate.sh"
}

# Enforce scripts/budgets.txt (MCP tools/list caps and WASM brotli report when present).
step_budgets() {
  require_ready budgets native-ready || return 1
  local args=(--mcp "$OG_TARGET_DIR/debug/og")
  if [ -f "$OG_EVIDENCE_DIR/size-gate.json" ]; then
    args+=(--size-report "$OG_EVIDENCE_DIR/size-gate.json")
  fi
  bun "$OG_ROOT/scripts/gate/budgets.ts" "${args[@]}"
}

# tsrs (og check) against tsgo on the engine's configs, every template, the
# test fixtures and scripts/tsrs-corpus (scripts/tsrs-diff.sh): a diagnostic tsgo
# reports and tsrs does not fails; every other difference is logged, not
# failed. In no lane; run it explicitly. Reads
# sources only, never a build output, so it waits for no step.
step_check_conformance() {
  if skip_unchanged check-conformance "check-conformance" "$(rule_conformance)"; then return $SKIP; fi
  scripts/tsrs-diff.sh
}

# Links, backticked paths and § citations in the guidance resolve (docrefs.ts).
step_docrefs() {
  if [ "${FORCE_ALL:-0}" != 1 ] && og_unchanged docrefs AGENTS.md README.md packages scripts/gate/docrefs.ts; then
    SKIP_NOTE="unchanged docs inputs"
    echo "SKIPPED docrefs: $SKIP_NOTE"
    return $SKIP
  fi
  bun scripts/gate/docrefs.ts
}

# Simulation crates link no renderer or GPU API (sim-deps.ts, cargo metadata).
step_sim_deps() {
  if [ "${FORCE_ALL:-0}" != 1 ] && og_unchanged sim-deps Cargo.toml Cargo.lock crates scripts/gate/sim-deps.ts; then
    SKIP_NOTE="unchanged dependency metadata"
    echo "SKIPPED sim-deps: $SKIP_NOTE"
    return $SKIP
  fi
  bun scripts/gate/sim-deps.ts
}

# Gate configuration invariants: nextest packages and GPU test runner wiring (gate-config.ts).
step_gate_config() {
  if [ "${FORCE_ALL:-0}" != 1 ] && og_unchanged gate-config .config/nextest.toml Cargo.toml Cargo.lock crates scripts/gate/gate-config.ts; then
    SKIP_NOTE="unchanged gate configuration inputs"
    echo "SKIPPED gate-config: $SKIP_NOTE"
    return $SKIP
  fi
  bun scripts/gate/gate-config.ts
}

# Single-source, anti-island, and anti-shim structural invariants (single-source.ts).
step_single_source() {
  if [ "${FORCE_ALL:-0}" != 1 ] && og_unchanged single-source crates packages scripts/gate/single-source.ts; then
    SKIP_NOTE="unchanged single-source inputs"
    echo "SKIPPED single-source: $SKIP_NOTE"
    return $SKIP
  fi
  bun scripts/gate/single-source.ts
}

step_engine_typecheck() {
  if [ "${FORCE_ALL:-0}" != 1 ] && og_unchanged engine-typecheck packages/engine packages/create packages/knowledge packages/launcher templates; then
    SKIP_NOTE="unchanged TypeScript inputs"
    echo "SKIPPED engine-typecheck: $SKIP_NOTE"
    return $SKIP
  fi
  og_need tsrs || return 1
  local cfg pids=() logs=() failed=0 i
  for cfg in tsconfig.json tsconfig.runtime.json tsconfig.templates.json; do
    local out="${GATE_LOGS:-${TMPDIR:-/tmp}}/typecheck-$cfg.log"
    logs+=("$out")
    tsrs -p "$OG_ROOT/packages/engine/$cfg" --noEmit --pretty false > "$out" 2>&1 &
    pids+=($!)
  done
  for i in "${!pids[@]}"; do
    if ! wait "${pids[$i]}"; then
      failed=1
      cat "${logs[$i]}" >&2
    fi
  done
  return "$failed"
}

# The tools' pins, checked once: wasm-bindgen must equal Cargo.lock (the
# same check `og doctor` reports and install-tools.sh installs; the shell
# needs it before og is built, so preflight and the bind step share it).
check_bindgen_lock() {
  local lock have
  lock="$(og_lock_version wasm-bindgen)" || return 1
  have="$(wasm-bindgen --version | awk '{print $2}')"
  [ "$lock" = "$have" ] || { og_err "wasm-bindgen $have does not match Cargo.lock $lock; run scripts/install-tools.sh"; return 1; }
}

step_preflight() {
  case " ${OG_GATE_STEPS:-} " in
    *' wasm-bindgen '*)
      og_need wasm-bindgen || return 1
      check_bindgen_lock || return 1 ;;
  esac
}

require_ready() {
  case " ${OG_GATE_RAN:-} " in *" $2 "*) return 0 ;; esac
  og_err "$1: $2 did not prepare the package in this run"
  return 1
}

step_native_ready() {
  require_ready native-ready rust-build || return 1
  sh packages/engine/scripts/build.sh --native
}

step_web_ready() {
  require_wasm web-ready && require_ready web-ready native-ready && require_ready web-ready wasm-bindgen || return 1
  OG_GATE_NATIVE_READY=1 sh packages/engine/scripts/build.sh
}

require_web_ready() {
  require_wasm "$1" && require_ready "$1" web-ready
}

continuation_key() {
  [ "${FORCE_ALL:-0}" = 1 ] && bun scripts/gate/continuation.ts key "$1"
}

step_bun_native() {
  require_ready bun-native native-ready || return 1
  local key rc
  key="$(continuation_key bun-native)" || key=""
  if [ -n "$key" ] && bun scripts/gate/continuation.ts reuse bun-native suite "$key"; then return 4; fi
  bun scripts/gate/bun.ts native; rc=$?
  if [ "$rc" = 0 ] && [ -n "$key" ]; then
    bun scripts/gate/continuation.ts pass bun-native suite "$key" || og_err 'bun-native: could not write continuation receipt'
  fi
  return "$rc"
}

step_bun_web() {
  require_web_ready bun-web || return 1
  local key rc
  key="$(continuation_key bun-web)" || key=""
  if [ -n "$key" ] && bun scripts/gate/continuation.ts reuse bun-web suite "$key"; then return 4; fi
  bun scripts/gate/bun.ts web; rc=$?
  if [ "$rc" = 0 ] && [ -n "$key" ]; then
    bun scripts/gate/continuation.ts pass bun-web suite "$key" || og_err 'bun-web: could not write continuation receipt'
  fi
  return "$rc"
}

# The test fixtures (tests/fixtures/*/, one per feature, each with a
# budget of 10 s warm): `og test` in each one whose inputs
# changed since it last passed (rule_fixture; --all runs every one). Runs up
# to OG_FIXTURE_JOBS (default 2) independent fixtures concurrently. A fixture
# that left a frame unchecked (no renderer) is reported SKIPPED and keeps no
# green mark, so the next gate with a GPU runs it.
step_fixtures() {
  local dir name log rc project ran="" unchanged="" unchecked="" bad="" t0 times=""
  local jobs="${OG_FIXTURE_JOBS:-2}" running=0
  local dirs=() names=() pids=()
  require_ready fixtures native-ready || return 1
  for dir in packages/create/template tests/fixtures/*/; do
    dir="${dir%/}"
    { [ -f "$dir/og-project.json" ] && [ -d "$dir/tests" ]; } || continue
    name="${dir##*/}"
    if skip_unchanged "fixture.$name" "fixture $name" "$(rule_fixture "$dir")"; then
      unchanged="$unchanged $name"
      continue
    fi
    og_green_clear "fixture.$name"
    dirs+=("$dir")
    names+=("$name")
  done
  local i=0 total="${#names[@]}"
  for ((i = 0; i < total; i++)); do
    dir="${dirs[$i]}"
    name="${names[$i]}"
    log="$GATE_LOGS/fixtures-$name.txt"
    (
      t0="$(date +%s)"
      rc=0
      if [ "$dir" = packages/create/template ]; then
        project="$GATE_LOGS/creation-skeleton"
        if OG_BIN="$OG_TARGET_DIR/debug/og" bun packages/create/bin/create.ts "$project" --no-prompt --force; then
          "$OG_TARGET_DIR/debug/og" test "$project" --jobs "${OG_TEST_JOBS:-2}"; rc=$?
        else
          rc=1
        fi
      else
        project="$dir"
        "$OG_TARGET_DIR/debug/og" test "$project" --jobs "${OG_TEST_JOBS:-2}"; rc=$?
      fi
      printf '%s\n' "$(( $(date +%s) - t0 ))" > "$log.time"
      printf '%s\n' "$rc" > "$log.rc"
      exit "$rc"
    ) > "$log" 2>&1 &
    pids+=($!)
    running=$((running + 1))
    if [ "$running" -ge "$jobs" ]; then
      wait "${pids[0]}" || true
      if [ "${#pids[@]}" -gt 1 ]; then pids=("${pids[@]:1}"); else pids=(); fi
      running=$((running - 1))
    fi
  done
  if [ "${#pids[@]}" -gt 0 ]; then
    for pid in "${pids[@]}"; do wait "$pid" || true; done
  fi
  for ((i = 0; i < total; i++)); do
    name="${names[$i]}"
    log="$GATE_LOGS/fixtures-$name.txt"
    rc="$(cat "$log.rc" 2>/dev/null || echo 1)"
    times="$times $name=$(cat "$log.time" 2>/dev/null || echo 0)s"
    cat "$log"
    if [ "$rc" -ne 0 ]; then
      bad="$bad $name"
    elif grep -Eq '[1-9][0-9]* GPU frame/expectation checks unchecked' "$log"; then
      unchecked="$unchecked $name"
    else
      ran="$ran $name"
      og_green_set "fixture.$name"
    fi
  done
  SKIP_NOTE=""
  og_say "fixtures:${times:- none run}"
  if [ -n "$bad" ]; then
    og_err "fixtures: failed:$bad"
    return 1
  fi
  PASS_NOTE="ran${ran:- none}${unchanged:+; unchanged$unchanged}${unchecked:+; unchecked (no renderer)$unchecked}${times:+;$times}"
  if [ -n "$unchecked" ]; then
    SKIP_NOTE="GPU checks unchecked:$unchecked (no passing step snapshot)"
    return $SKIP
  fi
  if [ -z "$ran" ]; then
    if [ -n "$unchecked" ]; then
      SKIP_NOTE="no renderer:$unchecked left their frames unchecked, so nothing was compared (no green mark)"
    else
      SKIP_NOTE="no fixture's inputs changed (${unchanged# }; --all runs them)"
    fi
    return $SKIP
  fi
}

# Every preview slot a release draws (create-game's previewSlots: each look,
# each variant and each UI pack's gallery card), cooked and run headless by the
# dev og through templates/looks/preview/render.ts on whatever adapter the host
# has. A slot that fails to cook or run fails here, not on the GPU host after a
# pack (scripts/release.sh previews). Frames are judged there, not here. The
# checkout's catalogue is packages/knowledge/looks/, so `packages` stands where
# a packed engine sits.
step_looks() {
  require_ready looks native-ready || return 1
  if skip_unchanged looks "looks" "$(bun scripts/gate/inputs.ts crates og-cli og-host-node) templates/looks packages/create packages/engine packages/knowledge scripts/release-dist.ts"; then
    return $SKIP
  fi
  local work="$GATE_LOGS/looks"
  rm -rf "$work"; mkdir -p "$work"
  [ "${OG_GATE_ASSETS_ENSURED:-}" = 1 ] || bun scripts/assets.ts ensure templates || return 1
  # shellcheck disable=SC2016 # the bun script takes its arguments from argv
  bun -e 'const [d, e, o] = process.argv.slice(1); const { creationOf } = await import(`${process.cwd()}/scripts/release-dist.ts`); require("node:fs").writeFileSync(o, JSON.stringify((await creationOf(d, e)).slots))' \
    "$OG_ROOT/packages/create" "$OG_ROOT/packages" "$work/slots.json" || return 1
  bun templates/looks/preview/render.ts --og "$OG_TARGET_DIR/debug/og" --out "$work/frames" --previews "$work/previews" --slots "$work/slots.json" --jobs "${OG_LOOK_JOBS:-2}"
}

# A completed project needs no og process. For an interrupted project og
# continues the exact remaining files in one type check, bundle and cook.
run_showcase() {
  local dir="$1" name="${1##*/}" log="$2" key="$3"
  if [ -n "$key" ] && [ -n "${OG_GATE_RESUME:-}" ]; then
    if bun scripts/gate/continuation.ts reuse showcase "$name" "$key"; then return 4; fi
    export OG_GATE_PREVIOUS_PLAYTESTS="${GATE_LOGS%/*}/$OG_GATE_RESUME/showcase-$name-$key"
  fi
  export OG_GATE_PLAYTESTS="$GATE_LOGS/showcase-$name-${key:-unkeyed}"
  "$OG_TARGET_DIR/debug/og" test "$dir" --jobs "${OG_TEST_JOBS:-auto}" --json > "$log.jsonl" || return 1
  bun scripts/gate/continuation.ts result showcase "$log.jsonl" || return $?
  if [ -n "$key" ]; then
    bun scripts/gate/continuation.ts pass showcase "$name" "$key" || og_err "showcase: could not record $name"
    mkdir -p "$OG_GATE_STATE/green" && printf '%s\n' "$key" > "$OG_GATE_STATE/green/showcase.$name"
  fi
}

# og test isolates budget runs within one project. Keep projects serial.
step_showcase() {
  local dir name log rc ran="" reused="" unchanged="" unchecked="" bad="" t0 times=""
  local jobs="${OG_FIXTURE_JOBS:-1}" running=0 key
  local dirs=() names=() pids=()
  require_ready showcase native-ready || return 1
  unset OG_GATE_PREVIOUS_PLAYTESTS OG_GATE_PLAYTESTS
  [ "${OG_GATE_ASSETS_ENSURED:-}" = 1 ] || bun scripts/assets.ts ensure showcase || return 1
  key="$(bun scripts/gate/continuation.ts key showcase)" || key=""
  [ -n "$key" ] || og_say 'showcase: unknown inputs, running without reuse'
  for dir in showcase/*/; do
    dir="${dir%/}"
    name="${dir##*/}"
    [ -f "$dir/og-project.json" ] && [ -d "$dir/tests" ] || continue
    if [ "$FORCE_ALL" != 1 ] && [ -n "$key" ] && [ "$(og_green_get "showcase.$name")" = "$key" ]; then
      unchanged="$unchanged $name"
      continue
    fi
    og_green_clear "showcase.$name"
    dirs+=("$dir")
    names+=("$name")
  done
  local i=0 total="${#names[@]}"
  for ((i = 0; i < total; i++)); do
    dir="${dirs[$i]}"
    name="${names[$i]}"
    log="$GATE_LOGS/showcase-$name.txt"
    (
      t0="$(date +%s)"
      run_showcase "$dir" "$log" "$key"; rc=$?
      printf '%s\n' "$(( $(date +%s) - t0 ))" > "$log.time"
      printf '%s\n' "$rc" > "$log.rc"
      exit "$rc"
    ) > "$log" 2>&1 &
    pids+=($!)
    running=$((running + 1))
    if [ "$running" -ge "$jobs" ]; then
      wait "${pids[0]}" || true
      if [ "${#pids[@]}" -gt 1 ]; then pids=("${pids[@]:1}"); else pids=(); fi
      running=$((running - 1))
    fi
  done
  if [ "${#pids[@]}" -gt 0 ]; then
    for pid in "${pids[@]}"; do wait "$pid" || true; done
  fi
  for ((i = 0; i < total; i++)); do
    name="${names[$i]}"
    log="$GATE_LOGS/showcase-$name.txt"
    rc="$(cat "$log.rc" 2>/dev/null || echo 1)"
    times="$times $name=$(cat "$log.time" 2>/dev/null || echo 0)s"
    cat "$log"
    case "$rc" in
      0) ran="$ran $name" ;;
      3) unchecked="$unchecked $name" ;;
      4) reused="$reused $name" ;;
      *) bad="$bad $name" ;;
    esac
  done
  SKIP_NOTE=""
  og_say "showcase:${times:- none run}"
  if [ -n "$bad" ]; then
    og_err "showcase: failed:$bad"
    return 1
  fi
  PASS_NOTE="ran${ran:- none}${reused:+; reused$reused}${unchanged:+; unchanged$unchanged}${unchecked:+; unchecked (no renderer)$unchecked}${times:+;$times}"
  if [ -n "$unchecked" ]; then
    SKIP_NOTE="GPU checks unchecked:$unchecked (no passing step snapshot)"
    return $SKIP
  fi
  if [ -z "$ran$reused" ]; then
    SKIP_NOTE="no showcase's inputs changed (${unchanged# }; --all runs them)"
    return $SKIP
  fi
}

# The browser runs in headless Chrome on WebGPU (`make web-reference`): the
# accessibility mirror and a page's scan of its controls (ui), og-tests' gfx
# scenes (crates/og-tests-web: gfx), three showcase playtests (racing-3d,
# open-world, action-3d), a lane's panic (lane-panic) and keyed footage (video). Run
# explicitly on any host with Chrome.
#
# Groups, each with the projects only it cooks and exports (two
# runs of one project in parallel would cook and export into the same
# directories), run OG_WEB_JOBS at a time (default 3, or 1 for serial), each
# group's output in $GATE_LOGS/web-reference/<group>.log, printed in order
# at the end; the step fails when any group does. Every run serves on its
# own port and starts Chrome with its own profile directory (port 0,
# mkdtemp: tests/web/serve.ts, cdp.ts).
WEB_GROUPS="ui gfx racing-3d open-world action-3d lane-panic video"
WEB_JOBS_DEFAULT=3

# Each web_<group> runs in packages/engine; non-zero when any of its runs failed.
# Release smoke playtest, autoplay, and accessibility mirror checks.
# The accessibility mirror over its settings screen, a
# screen reader's click, the live region and the page's preferences; a
# page scan's taps on the controls over the canvas.
web_ui() {
  local rc=0
  bun run test:release-smoke || rc=1
  bun tests/web/autoplay.ts || rc=1
  return "$rc"
}
# og-tests' scenes, each beside its tier's reference, else the recording
# tier's: a moved frame is reported for review; a missing, blank or wrongly
# sized one fails.
web_gfx() { bun tests/web/reference-gfx.ts; }
# The racing-3d showcase's tests/drive.og.ts played by its web export
# (playtest-frames.ts: its commands without its screenshots and quit, each
# frame captured at its screenshot's tick, 60 t): every frame at the canvas
# size and not blank, no engine or WebGPU error. Its frames land in
# dist/test-playtest-frames/racing-3d/ to look at, compared with nothing.
web_racing_3d() {
  bun tests/web/playtest-frames.ts --project showcase/racing-3d --playtest tests/drive.og.ts
}
web_open_world() {
  bun tests/web/playtest-frames.ts --project showcase/open-world --playtest tests/stream.og.ts
}
web_action_3d() {
  bun tests/web/playtest-frames.ts --project showcase/action-3d --playtest tests/intro.og.ts
}
# A panic inside a lane reaches the page as a crash within 5 s, not a hang
#, and the same fault single-threaded.
web_lane_panic() { bun tests/web/lane-panic.ts; }
# Keyed footage (`alpha true`): the video fixture's packed-alpha stream
# through copyExternalImageToTexture and the fold, its ramp against the
# host's own blend and the native frame's.
web_video() { bun tests/web/video-alpha.ts; }

# Safari on this Mac over WebDriver: the browser tests'
# lanes with --safari, then `og run --device safari` on a publish build of a
# 3D showcase and a 2D game. Safari admits one
# WebDriver session at a time, so the runs are serial; each one's output is
# in $GATE_LOGS/safari/<name>.log and the step fails when any run does.
# Runs on macOS with safaridriver enabled (`sudo safaridriver --enable`
# once); anywhere else it fails, never passes.
SAFARI_LANES="wire player export device motion-ticks"
SAFARI_PROJECTS="showcase/open-world showcase/pixel-2d"
step_safari() {
  local dir="$GATE_LOGS/safari" failed="" name rc p
  if [ "$(uname -s)" != Darwin ] || [ ! -x /usr/bin/safaridriver ]; then
    og_err "safari: needs macOS with /usr/bin/safaridriver (macrunner)"
    return 1
  fi
  og_lock_acquire "$og_gpu_root/safari" "gate Safari ($OG_ROOT)" || return 1
  og_need bun || return 1
  OG_GATE=1 sh packages/engine/scripts/build.sh || return 1
  # shellcheck disable=SC2086
  bun scripts/assets.ts ensure $SAFARI_PROJECTS tests/fixtures/motion-feet || return 1
  rm -rf "$dir"; mkdir -p "$dir"
  for name in $SAFARI_LANES; do
    (cd packages/engine && bun "tests/web/$name.ts" --safari) < /dev/null > "$dir/$name.log" 2>&1; rc=$?
    og_say "safari: $([ "$rc" = 0 ] && echo PASS || echo "FAIL (exit $rc)") $name"
    [ "$rc" = 0 ] || failed="$failed $name"
  done
  for p in $SAFARI_PROJECTS; do
    name="publish-$(basename "$p")"
    (cd packages/engine && bun tests/web/device.ts --safari --project "$p" --out "dist/test-safari/$name") < /dev/null > "$dir/$name.log" 2>&1; rc=$?
    og_say "safari: $([ "$rc" = 0 ] && echo PASS || echo "FAIL (exit $rc)") $name"
    [ "$rc" = 0 ] || failed="$failed $name"
  done
  for name in $failed; do
    og_say "---- safari $name"
    tail -n 40 "$dir/$name.log"
  done
  [ -z "$failed" ] || { og_err "safari: failed:$failed (logs in ${dir#"$OG_ROOT"/}/)"; return 1; }
}

# web_launch GROUP DIR: runs web_<GROUP> in the background, its output in
# DIR/GROUP.log; DIR/GROUP.rc appears last, when it has ended.
web_launch() {
  local g="$1" dir="$2"
  (
    t0="$(date +%s)"
    (cd "$OG_ROOT/packages/engine" && "web_$(gate_key "$g")") < /dev/null > "$dir/$g.log" 2>&1; rc=$?
    printf '%s\n' "$(( $(date +%s) - t0 ))" > "$dir/$g.time"
    printf '%s\n' "$rc" > "$dir/$g.rc"
  ) &
}

step_web_reference() {
  local jobs="${OG_WEB_JOBS:-$WEB_JOBS_DEFAULT}" dir="$GATE_LOGS/web-reference" pending="$WEB_GROUPS"
  local g running=0 failed="" times="" t0
  case "$jobs" in ''|0|*[!0-9]*) og_err "OG_WEB_JOBS must be a number from 1"; return 1 ;; esac
  if skip_unchanged web-reference "web-reference" "$(rule_web)"; then return $SKIP; fi
  og_need bun || return 1
  # The tests cook each project with packages/engine/native's og and serve
  # dist/web: this checkout's dev og and addon and the gate's wasm, never
  # what a release build or an older gate left there (the measure lane's
  # 0.3.0 og refused a showcase's newer asset types, 2026-10-24).
  require_web_ready web-reference || return 1
  rm -rf "$dir"; mkdir -p "$dir"
  og_say "web-reference: $(printf '%s' "$WEB_GROUPS" | og_words), $jobs at a time (OG_WEB_JOBS); logs in ${dir#"$OG_ROOT"/}/"
  t0="$(date +%s)"
  while [ -n "$pending" ] || [ "$running" -gt 0 ]; do
    while [ -n "$pending" ] && [ "$running" -lt "$jobs" ]; do
      g="${pending%% *}"
      pending="${pending#"$g"}"; pending="${pending# }"
      web_launch "$g" "$dir"
      running=$((running + 1))
      og_say "web-reference: $g started (+$(( $(date +%s) - t0 ))s)"
    done
    for g in $WEB_GROUPS; do
      [ -f "$dir/$g.rc" ] && [ ! -f "$dir/$g.done" ] || continue
      : > "$dir/$g.done"
      running=$((running - 1))
      if [ "$(cat "$dir/$g.rc")" = 0 ]; then
        og_say "web-reference: PASS $g ($(cat "$dir/$g.time")s)"
      else
        og_say "web-reference: FAIL $g (exit $(cat "$dir/$g.rc"), $(cat "$dir/$g.time")s)"
        failed="$failed $g"
      fi
      times="$times${times:+, }$g $(cat "$dir/$g.time")s"
    done
    sleep 1
  done
  wait
  for g in $WEB_GROUPS; do
    og_say ""
    og_say "---- web-reference $g (exit $(cat "$dir/$g.rc"), $(cat "$dir/$g.time")s)"
    cat "$dir/$g.log"
  done
  og_say ""
  og_say "web-reference: $(( $(date +%s) - t0 ))s at $jobs at a time: $times"
  PASS_NOTE="$jobs groups at a time: $times"
  if [ -n "$failed" ]; then
    og_err "web-reference: failed:$failed"
    return 1
  fi
}

# og-shape's determinism tests built for wasm32-wasip1 and run under
# wasmtime: the kernel's f64 arithmetic, own trig and exact predicates must
# give the web target the bits recorded natively.
# wasmtime comes from scripts/install-tools.sh.
step_shape_wasm32() {
  skip_unchanged shape-wasm32 "shape-wasm32" "$(bun scripts/gate/inputs.ts crates og-shape)" && return $SKIP
  command -v wasmtime >/dev/null || { og_err "shape-wasm32: no wasmtime; run scripts/install-tools.sh"; return 1; }
  local build_env
  build_env="$(bun "$OG_ROOT/scripts/build-env.ts" wasm 1 release)" || return 1
  eval "$build_env"
  CARGO_TARGET_WASM32_WASIP1_RUNNER=wasmtime \
    cargo test --locked --release --target wasm32-wasip1 -p og-shape --test tests determinism
}

# Miri UB & leak verification over pure-Rust core crates (single source in scripts/verify.sh).
step_miri() {
  skip_unchanged miri "miri" "$(bun scripts/gate/inputs.ts crates og-core og-lanes og-blob og-ecs og-audio og-runtime)" && return "$SKIP"
  "$OG_ROOT/scripts/verify.sh" miri
}

# Kani bounded model checking proofs over core contracts (single source in scripts/verify.sh).
step_kani() {
  skip_unchanged kani "kani" "$(bun scripts/gate/inputs.ts crates og-core og-blob og-lanes og-ecs)" && return "$SKIP"
  "$OG_ROOT/scripts/verify.sh" kani
}
