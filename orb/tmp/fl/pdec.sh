exec > /tmp/fl/pdec.log 2>&1; cd /home/user/workspace/repo; . .agents/environment; git checkout -q -f --detach foam-diag; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
rm -f /tmp/fl/donepd
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh dec /tmp/fl/og-diag /tmp/fl/diag.node /tmp/fl/v-dec.sh | grep -E "tar.gz|build id"; echo d > /tmp/fl/donepd
