cd /home/user/workspace/repo; . .agents/environment; git checkout -q crates/og-render/tests/volumetric.rs; git checkout -q --detach water-lamps-2; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/build2.sh water-lamps-2 waters-p; cp /tmp/sh.log /tmp/sh.p
echo B22 >> /tmp/sh.p
