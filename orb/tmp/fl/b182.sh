exec > /tmp/fl/b182.log 2>&1; rm -f /tmp/fl/done182
cd /home/user/workspace/repo; . .agents/environment
git checkout -q -f --detach shoal-scratch; bash /tmp/fast.sh cargo test --release -p og-render --lib table_error -- --nocapture; tail -30 /tmp/sh.log | cut -c1-300
d=/tmp/rtx/t-tab; rm -rf $d; mkdir -p $d
T(){ git checkout -q -f --detach $1; bash /tmp/fast.sh cargo test --release -p og-render $3 --no-run; tail -1 /tmp/sh.log; strip -o $d/$2 $(grep -oE "target/release/build/og-render/[^)]*" /tmp/sh.log | tail -1); }
T water-shoal-table t-new "--test tests"; T water-shoal-table lib --lib
cat > $d/job.sh <<'J'
#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
nvidia-smi -L; export WGPU_BACKEND=vulkan OG_GFX_BACKEND=vulkan XDG_RUNTIME_DIR=/tmp
mkdir -p /tmp/t/crates/og-render; cp lib t-new /tmp/t/crates/og-render/; cd /tmp/t/crates/og-render
for t in water_ volumetric warm fluid_over; do timeout 300 ./t-new $t --include-ignored --test-threads=1; echo "code $t $?"; done
timeout 300 ./lib water --ignored --test-threads=1; echo "code lib $?"
exit 0
J
chmod +x $d/job.sh; tar czf $d.tar.gz -C $d .; ls -la $d.tar.gz; echo d > /tmp/fl/done182
