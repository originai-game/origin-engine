p(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 $4 $5 $3 | grep -E "tar.gz|build id|rror" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
p /tmp/fl/lab-l m-l-base /tmp/fl/v-ms-l.sh /tmp/fl/og-base /tmp/fl/base.node; p /tmp/fl/lab-t m-t-base /tmp/fl/v-ms-t.sh /tmp/fl/og-base /tmp/fl/base.node
