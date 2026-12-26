#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
nvidia-smi -L; export WGPU_BACKEND=vulkan OG_GFX_BACKEND=vulkan
mkdir -p /tmp/t/crates/og-render; cp lib /tmp/t/crates/og-render/; cd /tmp/t/crates/og-render
./lib water --ignored --test-threads=1; echo "code $?" 
exit 0
