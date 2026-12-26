exec > /tmp/fl/b102.log 2>&1; rm -f /tmp/fl/done102 /tmp/rtx/d5v.tar.gz
cd /home/user/workspace/repo; . .agents/environment; git log --oneline -1
NOCHECK=--no-check LAB=/tmp/fl/lab-u bash /tmp/rtx/stage2.sh d5v /tmp/fl/og-sh /tmp/fl/sh.node /tmp/fl/v100.sh | grep -E "tar.gz|build id|rror" | cut -c1-300; rm -rf /tmp/rtx/d5v.dump /tmp/rtx/d5v
echo d > /tmp/fl/done102; bash /tmp/fl/chkb.sh water-shore
