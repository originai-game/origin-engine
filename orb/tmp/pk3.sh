until grep -q WLDONE /tmp/wl.log; do sleep 3; done
exec > /tmp/pk3.log 2>&1
cd /home/user/workspace/repo; . .agents/environment; git branch --show-current; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo "gen $?"
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh fy3 /tmp/og-y3 /tmp/w-y3.node /tmp/runs-y-shots.sh
bash /tmp/rtx/tools/vid.sh fy3 /tmp/runs-y-fw.sh
bash /tmp/water-optics/pk.sh w5 waters-old waters-mid waters-four waters-new
echo PK3DONE
