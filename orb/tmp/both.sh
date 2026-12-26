bash /tmp/fast.sh cargo test --release -p og-render --test tests -- shaders:: water_ && grep -q 'EXIT 0' /tmp/sh.log && cp /tmp/sh.log /tmp/sh-ok.log && bash /tmp/fast.sh cargo build --release -p og-render --example waters
echo ALLDONE >> /tmp/sh.log
