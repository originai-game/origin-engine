exec > /tmp/fl/b128.log 2>&1; rm -f /tmp/fl/done128; cd /home/user/workspace/repo; . .agents/environment
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh cms /tmp/fl/og-fd /tmp/fl/fd.node /tmp/fl/v98.sh | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/cms /tmp/rtx/cms.dump
echo d > /tmp/fl/done128
