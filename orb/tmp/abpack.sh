cd /home/user/workspace/repo; . .agents/environment
b=/tmp/rtx/ab; rm -rf $b $b.tar.gz; mkdir -p $b
bin() { cargo test -q -j 16 -p og-render --test tests --no-run --message-format json 2>/tmp/ab-$1.err | grep -o '"executable":"[^"]*tests-[^"]*"' | tail -1 | cut -d'"' -f4 | xargs -I{} strip -o $b/$1 {}; ls -la $b/$1; }
bin new
git apply -R /tmp/copy.patch && bin old; git apply /tmp/copy.patch
cat > $b/job.sh <<'J'
#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
export OG_GFX_BACKEND=vulkan
nvidia-smi --query-gpu=name,driver_version,clocks.sm --format=csv,noheader
chmod +x old new
for v in old new old2; do mkdir -p "$out/$v"; b=${v%2}
 DUMP_DIR="$out/$v" timeout 240 ./$b --nocapture --test-threads 1 fluid_over_water > "$out/$v.log" 2>&1; echo "$v $?" >> "$out/codes.txt"; done
exit 0
J
chmod +x $b/job.sh; tar czf $b.tar.gz -C $b .; ls -la $b.tar.gz; git status --short; echo PACKED
