# build2.sh <rev> <out>: the study's binary at a revision
cd /home/user/workspace/repo; b=$(git branch --show-current); git switch -q --detach $1
mkdir -p crates/og-render/examples; cp /tmp/water-optics/waters.rs crates/og-render/examples/
bash /tmp/fast.sh cargo build --release -p og-render --example waters
cp target/release/examples/waters /tmp/water-optics/$2; rm -r crates/og-render/examples; git switch -q $b; echo BUILT >> /tmp/sh.log
