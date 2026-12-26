exec > /tmp/fl/packf.log 2>&1; rm -f /tmp/fl/donepf
p(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-foam /tmp/fl/foam.node $3 | grep -E "tar.gz|build id|rror" | cut -c1-300; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
p /tmp/fl/lab-f45 f45 /tmp/fl/v-f.sh; p /tmp/fl/lab-f30 f30 /tmp/fl/v-f.sh; p /tmp/fl/lab-f45 fpush /tmp/fl/v-push.sh
p /tmp/fl/lab-a fstill /tmp/fl/v98.sh; p /tmp/fl/lab-a fshoal /tmp/fl/v99.sh
echo d > /tmp/fl/donepf
