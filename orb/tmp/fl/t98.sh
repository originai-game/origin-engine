while [ ! -f /tmp/fl/done98 ]; do sleep 2; done
. /tmp/fl/bfn.sh; b d3-pic3 og-render --lib w8
cat > /tmp/fl/job-w8.sh <<'J'
#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export XDG_RUNTIME_DIR=/tmp; date -u; nvidia-smi --query-gpu=name,driver_version --format=csv,noheader
for t in water river foam fluid; do echo "== $t"; timeout 500 ./w8 $t --include-ignored --test-threads=1 2>&1 | grep -E '^test |panicked|^error' -A2; done
date -u; exit 0
J
bash /tmp/tank/pack.sh w8 /tmp/fl/job-w8.sh /tmp/fl/w8 > /tmp/fl/t98.log 2>&1; tail -3 /tmp/fl/f-w8.log >> /tmp/fl/t98.log
BR=water-long-reach-2 bash /tmp/fl/go.sh cargo test --release -p og-render --lib river > /dev/null; cp /tmp/sh.log /tmp/fl/lr-river.log
echo d > /tmp/fl/t98.done
