set -eu
hook_name="${AMP_SANDBOX_LIFECYCLE_HOOK:-}"
case "$hook_name" in
  setup)
    log_file=/home/user/.cache/amp/logs/setup.log
    ;;
  resume)
    log_file=/home/user/.cache/amp/logs/resume.log
    ;;
  *)
  echo "Unknown lifecycle hook: $hook_name" >&2
  exit 2
    ;;
esac

if [ ! -d /home/user/workspace/repo ] && [ -z "${AMP_WORKSPACE_RESUME_SCRIPT:-}" ]; then
  exit 0
fi

mkdir -p /home/user/.cache/amp/logs
: > "$log_file"
if [ "$hook_name" = setup ]; then
  printf '%s' "${AMP_SANDBOX_SETUP_LOG_SANDBOX_ID:?}" > /home/user/.cache/amp/logs/setup.log.sandbox-id
fi
# Copies stdin to stdout through amp orb redact-output, which redacts the thread's secret
# values and known token formats. It must never lose hook output or stop the hook, so every
# failure falls back to copying the rest unchanged, as before this filter existed:
# - An amp release without the command fails before it reads stdin. Nothing is lost, so the
#   fallback is silent and its unknown-command error is dropped.
# - Any other failure can come after the filter has read some output. The text it held back
#   (at most one unfinished line) is lost and the rest is not redacted, so the log says so
#   before the rest, followed by the filter's own errors.
# The filter's stderr goes to a file instead of straight to the log because, on failure, it
# tells the two cases apart. On success it holds warnings, which follow the output. The check
# matches the error text of amp's command parser; if that text changes, an old release is
# reported as a failure, which is noisy but loses no output.
redact_output() {
  # Without a file for the errors, the cases cannot be told apart; copy unchanged.
  redact_errors="$(mktemp)" || { cat; return; }
  if amp orb redact-output 2>"$redact_errors"; then
    cat "$redact_errors" >&2
  else
    redact_status=$?
    if ! grep -q "unknown command 'redact-output'" "$redact_errors"; then
      echo "amp orb redact-output failed (exit $redact_status); the rest of the output is not redacted." >&2
      cat "$redact_errors" >&2
    fi
    cat
  fi
  rm -f "$redact_errors"
}
# The caller stops the setup hook's systemd scope as soon as this script exits, which also
# kills the filter before it writes what it has read, so a setup that fails fast would leave
# an empty log. Setup therefore closes its end of the filter's input and waits for the filter
# to finish. The wait is bounded because a background process the hook started can keep that
# input open; the scope stop ends such a process.
wait_for_setup_output_filter() {
  exec >/dev/null 2>&1
  filter_wait_until=$(( $(date +%s) + 5 ))
  while kill -0 "$redact_output_pid" 2>/dev/null && [ "$(date +%s)" -lt "$filter_wait_until" ]; do
    sleep 0.05
  done
}
run_hook() {
  (
    cd /home/user/workspace/repo 2>/dev/null || cd "${HOME:-/home/user}"
    if [ "$hook_name" = resume ] && [ -f /home/user/.env ]; then
      set -a
      . /home/user/.env
      set +a
    fi
    if command -v amp >/dev/null 2>&1; then
      # All later output of this subshell reads through the filter: the project pre-setup script,
      # the hook, and the messages below. The setup hook has no credential to fetch the thread's
      # fingerprints; the actor passes AMP_SECRET_ENV_NAMES next to the secret values, and the
      # filter redacts the values of those names. The resume hook has sourced ~/.env above,
      # which holds the credential and the names, so its filter can use both.
      #
      # The filter reads through a process substitution, not a pipe. Bash waits for every part
      # of a pipeline, and the filter only ends at the end of its input. A process that the hook
      # starts in the background without redirecting its output keeps that input open, so a
      # pipeline would only end when that process exits, and the resume would run into the wait
      # limit below. Bash does not wait for a process substitution: the hook counts as finished
      # when it exits, and its exit code stays the subshell's. The filter keeps running and
      # redacts the background process's later output into the log, so the log can still grow
      # after this script exits. Do not stop the filter when the hook exits: the background
      # process's next write would then fail with SIGPIPE, which can stop the user's services.
      exec > >(redact_output) 2>&1
      if [ "$hook_name" = setup ]; then
        redact_output_pid=$!
        trap wait_for_setup_output_filter EXIT
      fi
    fi
    if [ "$hook_name" = setup ] && [ -n "${AMP_PROJECT_PRE_SETUP_SCRIPT:-}" ]; then
      set +e
      bash "$AMP_PROJECT_PRE_SETUP_SCRIPT"
      status=$?
      set -e
      if [ "$status" -ne 0 ]; then
        echo "Project pre-setup script failed (exit $status)." >&2
        return 125
      fi
    fi
    workspace_status=0
    if [ "$hook_name" = resume ] && [ -n "${AMP_WORKSPACE_RESUME_SCRIPT:-}" ]; then
      set +e
      bash "$AMP_WORKSPACE_RESUME_SCRIPT"
      workspace_status=$?
      set -e
      rm -f "$AMP_WORKSPACE_RESUME_SCRIPT"
      if [ "$workspace_status" -ne 0 ]; then
        echo "Workspace resume script failed (exit $workspace_status)." >&2
      fi
    fi
    hook_path="/home/user/workspace/repo/.agents/$hook_name"
    hook_status=0
    if [ -f "$hook_path" ]; then
      if [ ! -x "$hook_path" ]; then
        echo "Repository lifecycle hook (.agents/$hook_name) exists but is not executable." >&2
        return 126
      fi
      set +e
      "$hook_path"
      hook_status=$?
      set -e
    fi
    if [ "$hook_status" -ne 0 ]; then
      return "$hook_status"
    fi
    if [ "$workspace_status" -ne 0 ]; then
      return 125
    fi
  ) > "$log_file" 2>&1
}

if [ "$hook_name" = setup ]; then
  run_hook
  exit $?
fi

# Detach the background hook from this script's stdio: the caller waits for those pipes to
# close, and a hook that outlives the wait below would otherwise hold them open.
status_file="$(mktemp)"
(
  set +e
  run_hook
  echo $? > "$status_file"
) </dev/null >/dev/null 2>&1 &
hook_pid=$!
wait_until=$(( $(date +%s) + ${AMP_SANDBOX_LIFECYCLE_HOOK_WAIT_SECONDS:-10} ))
while kill -0 "$hook_pid" 2>/dev/null; do
  if [ "$(date +%s)" -ge "$wait_until" ]; then
    echo "amp-resume-hook-wait-timeout:${AMP_SANDBOX_LIFECYCLE_HOOK_WAIT_SECONDS:-10}"
    echo "Repository resume hook (.agents/resume) is still running after ${AMP_SANDBOX_LIFECYCLE_HOOK_WAIT_SECONDS:-10} seconds; continuing without waiting. Check $log_file." >&2
    disown "$hook_pid" 2>/dev/null || true
    exit 0
  fi
  sleep 0.05
done
wait "$hook_pid" || true
if [ -f "$status_file" ]; then
  exit "$(cat "$status_file")"
fi
exit 1