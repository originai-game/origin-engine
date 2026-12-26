. /tmp/fl/bfn.sh; rm -f /tmp/fl/dvt /tmp/fl/dvo /tmp/fl/done157
b side-old og-render "--test tests" dvo; b water-dive og-render "--test tests" dvt
strip -o /tmp/rtx/gt/old /tmp/fl/dvo; strip -o /tmp/rtx/gt/new /tmp/fl/dvt
printf '#!/bin/bash\nout="$GPU_JOB_OUTPUT_DIR"; exec > "$out/log.txt" 2>&1; nvidia-smi --query-gpu=name --format=csv\n./old volumetric --include-ignored --test-threads 1\n./new volumetric --include-ignored --test-threads 1\nexit 0\n' > /tmp/rtx/gt/job.sh
tar czf /tmp/rtx/gt.tar.gz -C /tmp/rtx/gt .; echo d > /tmp/fl/done157
