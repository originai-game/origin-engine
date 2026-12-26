#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec > "$out/log.txt" 2>&1
./new fluid --include-ignored --nocapture --test-threads 1
exit 0
