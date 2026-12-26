exec > /tmp/fl/pk94.log 2>&1; rm -f /tmp/fl/donep
cd /home/user/workspace/repo; . .agents/environment
NOCHECK=--no-check LAB=/tmp/fl/lab-l bash /tmp/rtx/stage2.sh d3$1 /tmp/fl/og-$1 /tmp/fl/$1.node /tmp/fl/v94.sh; rm -rf /tmp/rtx/d3$1.dump /tmp/rtx/d3$1; echo d > /tmp/fl/donep
