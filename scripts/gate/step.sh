#!/usr/bin/env bash
# A real child process: $$ must identify the resource holder, not its parent.
set -u -o pipefail
. "$(dirname "$0")/../lib.sh"
cd "$OG_ROOT" || exit 1
SKIP=3
SKIP_NOTE="" PASS_NOTE=""
WASM_TRIPLE=wasm32-unknown-unknown
WASM_PROFILE_DEFAULT=wasm-test
export OG_GATE=1
export OG_BUN_TEST_TIMEOUT="${OG_BUN_TEST_TIMEOUT:-30000}"

gate_key() { printf '%s' "$1" | tr '-' '_'; }
rule_wasm() { bun scripts/gate/inputs.ts crates og-host-web og-render; }
rule_web() { echo .; }
rule_conformance() { echo .; }
rule_fixture() { bun scripts/gate/inputs.ts fixture "$1"; }
skip_unchanged() {
  [ "$FORCE_ALL" != 1 ] || return 1
  local key="$1" what="$2"
  shift 2
  # Unknown files force execution, even if none of the known inputs moved.
  bun scripts/gate/inputs.ts unchanged "$key" "$@" || return 1
  SKIP_NOTE="unchanged dependency inputs"
  echo "SKIPPED $what: $SKIP_NOTE"
}
. "$OG_ROOT/scripts/gate/commands.sh"

now_s() {
  local t
  t="$(date +%s.%N 2>/dev/null || true)"
  case "$t" in
    *[!0-9.]*|'') bun -e 'console.log((performance.timeOrigin + performance.now()) / 1000)' ;;
    *) printf '%s\n' "$t" ;;
  esac
}

case "$1" in
  # nextest schedules by adapter memory. Showcases enforce GPU time
  # ceilings, so another render job must not share their timestamps.
  rust-gpu|showcase)
    [ -z "${GATE_LOGS:-}" ] || now_s > "$GATE_LOGS/$1.resource-start"
    og_gpu_acquire_all "gate $1 ($PWD)" || exit 1
    [ -z "${GATE_LOGS:-}" ] || now_s > "$GATE_LOGS/$1.command-start" ;;
  bun-native|fixtures|looks|browser)
    [ -z "${GATE_LOGS:-}" ] || now_s > "$GATE_LOGS/$1.resource-start"
    og_gpu_acquire "gate $1 ($PWD)" 2048 || exit 1
    [ -z "${GATE_LOGS:-}" ] || now_s > "$GATE_LOGS/$1.command-start" ;;
  web-reference|safari)
    [ -z "${GATE_LOGS:-}" ] || now_s > "$GATE_LOGS/$1.resource-start"
    og_gpu_acquire "gate $1 ($PWD)" 4096 || exit 1
    [ -z "${GATE_LOGS:-}" ] || now_s > "$GATE_LOGS/$1.command-start" ;;
esac
case "$1" in
  rust-build) bun scripts/gate/native.ts build; exit $? ;;
  rust-cpu) bun scripts/gate/native.ts cpu; exit $? ;;
  rust-gpu) bun scripts/gate/native.ts gpu; exit $? ;;
  bun-quick)
    rc=0
    if [ "$FORCE_ALL" != 1 ] && og_unchanged bun-quick.locks scripts/lock.sh scripts/test-locks.ts; then
      echo "SKIPPED lock tests: lock scripts unchanged since $OG_GREEN"
    else
      bun test ./scripts/test-locks.ts && og_green_set bun-quick.locks || rc=$?
    fi
    if [ "$rc" = 0 ]; then
      if [ "$FORCE_ALL" != 1 ] && og_unchanged bun-quick.landing scripts/land.sh scripts/lock.sh scripts/test-landing.ts; then
        echo "SKIPPED landing tests: landing scripts unchanged since $OG_GREEN"
      else
        bun test ./scripts/test-landing.ts && og_green_set bun-quick.landing || rc=$?
      fi
    fi
    if [ "$rc" = 0 ]; then
      if [ "$FORCE_ALL" != 1 ] && og_unchanged bun-quick.guards scripts/gate scripts/check.sh scripts/lib.sh scripts/size-gate.sh scripts/clean-targets.sh scripts/test-gate-guards.sh packages/engine/scripts/build.sh; then
        echo "SKIPPED gate guard tests: gate scripts unchanged since $OG_GREEN"
      else
        scripts/test-gate-guards.sh && og_green_set bun-quick.guards || rc=$?
      fi
    fi
    [ "$rc" != 0 ] || {
      script_tests=()
      while IFS= read -r file; do
        script_tests+=("./$file")
      done < <(find scripts -name '*.test.ts' | sort)
      bun test --timeout="$OG_BUN_TEST_TIMEOUT" "${script_tests[@]}" && bun scripts/gate/bun.ts quick
      rc=$?
    } ;;
  browser)
    require_web_ready browser || exit 1
    # packages/engine's test:browser is the one list of the browser tests;
    # each runs even when one before it failed. Shared-project tests
    # (wire|player|export|unsupported) stay serialized on one lane while
    # independent scripts run up to OG_BROWSER_JOBS (default 2) at a time.
    tests="$(bun -e 'console.log(require("./packages/engine/package.json").scripts["test:browser"])' | grep -o 'tests/web/[a-z0-9-]*\.ts')"
    [ -n "$tests" ] && rc=0 || { og_err "browser: packages/engine's test:browser names no tests/web file"; rc=1; }
    key="$(continuation_key browser)" || key=""
    browser_jobs="${OG_BROWSER_JOBS:-2}"
    serial_tests=()
    parallel_tests=()
    for test in $tests; do
      name="${test##*/}"; name="${name%.ts}"
      if [ -n "$key" ] && bun scripts/gate/continuation.ts reuse browser "$name" "$key"; then continue; fi
      case "$name" in
        wire|player|export|unsupported) serial_tests+=("$test") ;;
        *) parallel_tests+=("$test") ;;
      esac
    done
    browser_dir="${GATE_LOGS:-${TMPDIR:-/tmp}}/browser"
    mkdir -p "$browser_dir"
    run_browser_one() {
      local test="$1" name="${1##*/}" log
      name="${name%.ts}"
      log="$browser_dir/$name.log"
      (cd packages/engine && bun "$test") > "$log" 2>&1
      local trc=$?
      printf '%s\n' "$trc" > "$browser_dir/$name.rc"
      if [ "$trc" = 0 ] && [ -n "$key" ]; then
        bun scripts/gate/continuation.ts pass browser "$name" "$key" || og_err "browser: could not write $name continuation receipt"
      fi
      return "$trc"
    }
    pids=()
    if [ "${#serial_tests[@]}" -gt 0 ]; then
      (
        for t in "${serial_tests[@]}"; do
          run_browser_one "$t" || true
        done
      ) &
      pids+=($!)
    fi
    par_slots=$(( browser_jobs > 1 ? browser_jobs - ( ${#serial_tests[@]} > 0 ? 1 : 0 ) : 1 ))
    running=0
    par_pids=()
    for t in "${parallel_tests[@]}"; do
      if [ "$browser_jobs" -le 1 ]; then
        run_browser_one "$t" || true
      else
        run_browser_one "$t" &
        par_pids+=($!)
        running=$((running + 1))
        if [ "$running" -ge "$par_slots" ]; then
          wait "${par_pids[0]}" || true
          if [ "${#par_pids[@]}" -gt 1 ]; then par_pids=("${par_pids[@]:1}"); else par_pids=(); fi
          running=$((running - 1))
        fi
      fi
    done
    for pid in "${par_pids[@]:-}" "${pids[@]:-}"; do
      [ -z "$pid" ] || wait "$pid" || true
    done
    for test in "${serial_tests[@]}" "${parallel_tests[@]}"; do
      name="${test##*/}"; name="${name%.ts}"
      [ -f "$browser_dir/$name.log" ] && cat "$browser_dir/$name.log"
      if [ "$(cat "$browser_dir/$name.rc" 2>/dev/null || echo 1)" != 0 ]; then
        rc=1
      fi
    done ;;
  *) "step_$(gate_key "$1")"; rc=$? ;;
esac
if [ "$rc" = 0 ]; then og_green_set "$1"; elif [ "$rc" != 3 ] && [ "$rc" != 4 ]; then og_green_clear "$1"; fi
[ -z "$SKIP_NOTE" ] || echo "$SKIP_NOTE"
[ -z "$PASS_NOTE" ] || echo "$PASS_NOTE"
exit "$rc"
