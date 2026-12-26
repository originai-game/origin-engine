export XDG_RUNTIME_DIR=/tmp/xdg; mkdir -p /tmp/xdg
BR=water-fall-order bash /tmp/fl/go.sh cargo test --release -p og-render --test tests; cp /tmp/sh.log /tmp/fl/e5.log
BR=water-local-order bash /tmp/fl/go.sh cargo test --release -p og-render --lib visual_fluid -- --include-ignored --test-threads=1; cp /tmp/sh.log /tmp/fl/e6.log
bash /tmp/fl/chkb.sh water-fall-order; cp /tmp/check.log /tmp/fl/ck-order.log
echo d > /tmp/fl/donefin
