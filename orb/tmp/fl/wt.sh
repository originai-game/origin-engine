rm -f /tmp/fl/donew; export XDG_RUNTIME_DIR=/tmp/xdg
for b in water-local water-local-old; do BR=$b bash /tmp/fl/go.sh cargo test --release -p og-render --test tests water_is_lit -- --include-ignored --nocapture; cp /tmp/sh.log /tmp/fl/wt-$b.log; done; echo d > /tmp/fl/donew
