# slot.sh TAG [sed expr on visual_fluid.wgsl]: runs diag_slot in the working tree and puts everything back
cd /home/user/workspace/repo; W=crates/og-render-data/shaders/visual_fluid.wgsl; F=crates/og-render/src/systems/fluids/visual_fluid.rs; C=crates/og-render/src/renderer/config.rs
cp $F /tmp/slot.keep.rs; cp $W /tmp/slot.keep.wgsl
cat /tmp/water-diag/slot.rs >> $F; [ -n "$2" ] && sed -i "$2" $W; git diff --stat -- $W
sed -i 's/^            allow_software: false,/            allow_software: true,/' $C
bash /tmp/gt.sh diag_slot > /tmp/slot-$1.log 2>&1
cp /tmp/slot.keep.rs $F; cp /tmp/slot.keep.wgsl $W; git checkout -- $C; echo "== $1"; grep -E "thick|panicked|error|test result" /tmp/slot-$1.log
