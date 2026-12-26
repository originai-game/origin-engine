#!/bin/bash
mkdir -p /tmp/hbparts && cp part.* /tmp/hbparts/ && ls -la /tmp/hbparts > "$GPU_JOB_OUTPUT_DIR/ls.txt"
