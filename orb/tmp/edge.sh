cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/edge.log 2>&1
F=crates/og-render/src/systems/water/river.rs
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo gen $?
cp /tmp/river-mix.rs $F
echo OLDCODE; cargo test --release -p og-render --lib systems::water::river 2>&1 | tail -30
cp /tmp/river-new.rs $F; touch $F
echo NEWCODE; cargo test --release -p og-render --lib systems::water::river 2>&1 | tail -15
git diff --stat; echo EDGEDONE
