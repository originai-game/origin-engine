# Builds the new ribbon and main's with the refresh timed, then runs world-study on both in turn.
cd /home/user/workspace/repo; . .agents/environment
F=crates/og-render/src/systems/water/fields.rs
W="crates/og-env/src/river.rs crates/og-env/src/river/channel.rs crates/og-render/src/systems/water/river.rs"
git diff -- $W > /tmp/ribbon.patch; test -s /tmp/ribbon.patch || exit 1
sed -i 's/^\( *\)mesh\.refresh(queue, c);/\1let t0 = std::time::Instant::now(); mesh.refresh(queue, c); eprintln!("RIVER {:.4}", t0.elapsed().as_secs_f64() * 1e3);/' $F
bash /tmp/water-diag/build.sh rn
git apply -R /tmp/ribbon.patch; bash /tmp/water-diag/build.sh ro; git apply /tmp/ribbon.patch
git restore $F; git status --short
echo BUILT
