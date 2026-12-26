#!/bin/bash
export OG_GFX_BACKEND=vulkan
mkdir -p crates/og-render && cd crates/og-render
../../t --include-ignored --test-threads=1 water_light fluid_over_water > "$GPU_JOB_OUTPUT_DIR/t.log" 2>&1; echo EXIT $? >> "$GPU_JOB_OUTPUT_DIR/t.log"
