#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
nvidia-smi -L; export WGPU_BACKEND=vulkan OG_GFX_BACKEND=vulkan XDG_RUNTIME_DIR=/tmp
mkdir -p /tmp/t/crates/og-render; cp lib t-new /tmp/t/crates/og-render/; cd /tmp/t/crates/og-render
for t in water_ volumetric warm fluid_over; do timeout 300 ./t-new $t --include-ignored --test-threads=1; echo "code $t $?"; done
timeout 300 ./lib water --ignored --test-threads=1; echo "code lib $?"
exit 0
