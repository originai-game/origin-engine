R=/home/user/workspace/repo; . $R/.agents/environment; while ! grep -q DVDONE /tmp/sh.log; do sleep 2; done
cd /tmp/fallw; rm -f /tmp/fw-dump/*.txt /tmp/fw-dump/*.bin; RIVER_DUMP=/tmp/fw-dump OG_RENDERER=none OG_NATIVE_ADDON=/tmp/w-rd.node OG_ENGINE_PACKAGE=$R/packages/engine timeout 900 /tmp/og-rd run . --no-check --headless --seed 5381 --commands "0.1:quit" --json > /dev/null 2> /tmp/fw-dump/err; echo "EXIT dump $?" >> /tmp/dumpbed.log
cp /tmp/cams.tmp /tmp/fw-dump/cams.txt; bash /tmp/dv.sh; echo ALL >> /tmp/dumpbed.log
