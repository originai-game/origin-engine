exec > /tmp/fl/b131.log 2>&1; rm -f /tmp/fl/done131
while [ ! -e /tmp/fl/done130 ]; do sleep 1; done
cd /home/user/workspace/repo; . .agents/environment
RE(){ d=$(mktemp -d); tar xzf /tmp/rtx/$1.tar.gz -C $d; cp $3 $d/runs.sh; tar czf /tmp/rtx/$2.tar.gz -C $d .; rm -rf $d; }
RE se-new sm-new /tmp/fl/v-ms-t.sh; RE se-old sm-old /tmp/fl/v-ms-t.sh
sed 's/for v in falls brink ledge pool shoal stone/for v in ledge shoal stone/' /tmp/fl/v98.sh > /tmp/fl/v98b.sh
ST(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 $3 $4 $5 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
ST /tmp/fl/lab-a ae-new /tmp/fl/og-se /tmp/fl/se.node /tmp/fl/v98b.sh
git checkout -q -f --detach 8aeb23a425; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
ST /tmp/fl/lab-a ae-old /tmp/fl/og-diag /tmp/fl/diag.node /tmp/fl/v98b.sh
echo d > /tmp/fl/done131
