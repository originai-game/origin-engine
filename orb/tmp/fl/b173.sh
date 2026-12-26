exec > /tmp/fl/b173.log 2>&1; rm -f /tmp/fl/done173
cd /home/user/workspace/repo; . .agents/environment
B(){ git checkout -q -f --detach $1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log; cp target/release/og /tmp/fl/og-w; cp target/release/libog_host_node.so /tmp/fl/w.node; }
ST(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-w /tmp/fl/w.node $3 | grep -E "tar.gz|build id" | cut -c1-160; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
d=/tmp/rtx/t-dep; rm -rf $d; mkdir -p $d
T(){ git checkout -q -f --detach $1; bash /tmp/fast.sh cargo test --release -p og-render $3 --no-run; tail -1 /tmp/sh.log; strip -o $d/$2 $(grep -oE "target/release/build/og-render/[^)]*" /tmp/sh.log | tail -1); }
T water-local t-new "--test tests"; T water-local-old t-old "--test tests"; T water-depth-wip lib --lib
cat > $d/job.sh <<'J'
#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
nvidia-smi -L; export WGPU_BACKEND=vulkan OG_GFX_BACKEND=vulkan XDG_RUNTIME_DIR=/tmp
mkdir -p /tmp/t/crates/og-render; cp lib t-new t-old /tmp/t/crates/og-render/; cd /tmp/t/crates/og-render
for t in t-new t-old; do echo "== $t"; timeout 200 ./$t water_is_lit --include-ignored --nocapture; echo "code $t $?"; done
timeout 300 ./t-new volumetric --include-ignored --test-threads=1; echo "code volumetric $?"
timeout 300 ./t-new warm --include-ignored --test-threads=1; echo "code warm $?"
timeout 300 ./lib water --ignored --test-threads=1; echo "code lib $?"
exit 0
J
chmod +x $d/job.sh; tar czf $d.tar.gz -C $d .; ls -la $d $d.tar.gz
for q in fd:205ad2e9c9 fin:water-depth-wip; do n=${q%%:*}; B ${q#*:}; ST /tmp/fl/lab-g g-$n /tmp/fl/v-gt.sh; ST /tmp/fl/lab-s s-$n /tmp/fl/v-ts.sh; ST /tmp/fl/lab-a a-$n /tmp/fl/v-ta.sh; [ $n = fin ] && ST /tmp/fl/lab-g p-$n /tmp/fl/v-g.sh; done
echo d > /tmp/fl/done173
