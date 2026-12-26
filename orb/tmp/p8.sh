exec > /tmp/p8.log 2>&1
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh g8 /tmp/og-g7 /tmp/w-g7.node /tmp/runs-x-fw.sh; echo P8DONE
