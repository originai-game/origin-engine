while pgrep -f chkb.sh >/dev/null; do sleep 1; done
rm -f /tmp/fl/dones4
BR=water-sparks bash /tmp/fl/go.sh cargo test --release -p og-render --test shaders --test wgsl_rules --test shader_loops; cp /tmp/sh.log /tmp/fl/shad.log
BR=water-sparks bash /tmp/fl/go.sh cargo test --release -p og-render --lib --no-run; T=$(grep -oE 'Executable unittests .*\((.*)\)' /tmp/sh.log | sed 's/.*(\(.*\))/\1/'); cp /home/user/workspace/repo/$T /tmp/fl/new2
bash /tmp/tank/pack.sh s4 /tmp/fl/job-s4.sh /tmp/fl/base /tmp/fl/new /tmp/fl/new2; echo d>/tmp/fl/dones4
