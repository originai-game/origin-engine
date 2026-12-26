cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done5; exec > /tmp/fl/b5.log 2>&1
git checkout -q --detach water-bed-foam; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; python3 /tmp/fl/scan.py $PWD
bash /tmp/fast.sh cargo test --release -p og-render --lib --no-run; grep -A9 '^error' /tmp/sh.log | head -40; tail -1 /tmp/sh.log
cp $(grep Executable /tmp/sh.log | tail -1 | sed 's/.*(\(.*\))/\1/') /tmp/fl/scan; git checkout -q -- crates; git status --short; export XDG_RUNTIME_DIR=/tmp
i=0; for g in "1.0" "exposed" "saturate(2.0 * exposed)" "smoothstep(0.1, 0.5, exposed)" "smoothstep(0.1, 0.3, exposed)" "smoothstep(0.2, 0.5, exposed)"; do echo "== $g"; GATE="$g" timeout 400 /tmp/fl/scan scan_gate --nocapture 2>&1 | grep -E 'rocked|fallen|panicked|ignored|adapter' ; done
echo DONE > /tmp/fl/done5
