while ! grep -q 'EXIT dump' /tmp/dumpbed.log; do sleep 2; done
cp /tmp/cams.tmp /tmp/fw-dump/cams.txt; cd /home/user/workspace/repo
cp crates/og-render/src/systems/water/fall/mod.rs /tmp/keep.fallmod.rs; cp crates/og-render/src/systems/water/river.rs /tmp/keep.rriver.rs
cp crates/og-render/src/systems/water/fall/fluid.rs /tmp/keep.ffluid.rs; python3 -I /tmp/diagview.py
bash /tmp/fast.sh cargo test --release -p og-render --lib -- diag_ --nocapture --test-threads=1
cp /tmp/keep.fallmod.rs crates/og-render/src/systems/water/fall/mod.rs; cp /tmp/keep.rriver.rs crates/og-render/src/systems/water/river.rs
cp /tmp/keep.ffluid.rs crates/og-render/src/systems/water/fall/fluid.rs; echo DVDONE >> /tmp/sh.log
