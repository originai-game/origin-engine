# go.sh <cmd...>: check out water-instances, run through fast.sh, touch done
rm -f /tmp/fl/donec; cd /home/user/workspace/repo; . .agents/environment; git checkout -q -f --detach ${BR:-water-instances}; bash /tmp/fast.sh "$@"; echo d > /tmp/fl/donec
