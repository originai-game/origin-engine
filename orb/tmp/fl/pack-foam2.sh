exec > /tmp/fl/packf.log 2>&1; rm -f /tmp/fl/donepf
cd /home/user/workspace/repo; git checkout -q -f --detach foam-diag; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
p(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-diag /tmp/fl/diag.node $3 | grep -E "tar.gz|build id|rror" | cut -c1-300; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
p /tmp/fl/lab-f45 g45 /tmp/fl/v-f.sh; p /tmp/fl/lab-f30 g30 /tmp/fl/v-f.sh; p /tmp/fl/lab-f45 gpush /tmp/fl/v-push.sh
echo d > /tmp/fl/donepf
