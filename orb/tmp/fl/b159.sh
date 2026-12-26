while [ ! -f /tmp/fl/done158 ]; do sleep 1; done
. /tmp/fl/bfn.sh; b bub-old og-render "--lib" bo; b bub-new og-render "--lib" bn; cp /tmp/sh.log /tmp/fl/b159.sh.log
strip -o /tmp/rtx/bu/old /tmp/fl/bo; strip -o /tmp/rtx/bu/new /tmp/fl/bn; rm -f /tmp/rtx/bu/t
printf '#!/bin/bash\nout="$GPU_JOB_OUTPUT_DIR"; exec > "$out/log.txt" 2>&1\nfor t in old new; do echo "=== $t"; ./$t water_fluids --include-ignored --nocapture --test-threads 1; done\nexit 0\n' > /tmp/rtx/bu/job.sh; tar czf /tmp/rtx/bu.tar.gz -C /tmp/rtx/bu .; echo d > /tmp/fl/done159
