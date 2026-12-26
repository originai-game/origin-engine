while [ ! -f /tmp/fl/done126 ]; do sleep 1; done; exec > /tmp/fl/b127.log 2>&1; rm -f /tmp/fl/done127; cd /home/user/workspace/repo; . .agents/environment
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh car /tmp/fl/og-fd /tmp/fl/fd.node /tmp/fl/v-car.sh | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/car /tmp/rtx/car.dump
echo d > /tmp/fl/done127
