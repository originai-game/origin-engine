bash /tmp/fl/chkb.sh water-fall-order; cp /tmp/check.log /tmp/fl/ck-order.log
BR=water-fall-order bash /tmp/fl/go.sh cargo test --release -p og-render --test tests; cp /tmp/sh.log /tmp/fl/e5.log
BR=water-fall-order bash /tmp/fl/go.sh cargo test --release -p og-render --lib visual_fluid; cp /tmp/sh.log /tmp/fl/e6.log
echo d > /tmp/fl/donefin
