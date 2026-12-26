while [ ! -f /tmp/fl/done155 ]; do sleep 1; done
. /tmp/fl/bfn.sh; rm -f /tmp/fl/bubt; b bub-diag og-render "--lib" bubt; mkdir -p /tmp/rtx/bu; strip -o /tmp/rtx/bu/t /tmp/fl/bubt
printf '#!/bin/bash\nout="$GPU_JOB_OUTPUT_DIR"; exec > "$out/log.txt" 2>&1\n./t bubble_ends --include-ignored --nocapture --test-threads 1\nexit 0\n' > /tmp/rtx/bu/job.sh; chmod +x /tmp/rtx/bu/job.sh; tar czf /tmp/rtx/bu.tar.gz -C /tmp/rtx/bu .; echo d > /tmp/fl/done156
