p(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-diag /tmp/fl/diag.node $3 | grep -E "tar.gz|build id|rror" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
p /tmp/fl/lab-l m-l-new /tmp/fl/v-ms-l.sh; p /tmp/fl/lab-t m-t-new /tmp/fl/v-ms-t.sh
p /tmp/fl/lab-t rim /tmp/fl/v-rim.sh; p /tmp/fl/lab-k dry-k /tmp/fl/v-k.sh; p /tmp/fl/lab-s dry-s /tmp/fl/v-s.sh
