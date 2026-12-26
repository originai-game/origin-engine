exec > /tmp/b19.log 2>&1
cd /home/user/workspace/repo; . .agents/environment
git checkout -q --detach water-lamps-2; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo gen $?; git status --short | head
for p in "water-light-3 a" "water-lamps m" "water-lamps-2 n"; do set -- $p; bash /tmp/build2.sh $1 waters-$2; tail -n 2 /tmp/sh.log; done
bash /tmp/fast.sh cargo test --release -p og-render --lib --test tests --no-run; tail -n 1 /tmp/sh.log
T=$(grep 'tests/' /tmp/sh.log | grep -oE 'target/release/[^)]*' | tail -1); (cd crates/og-render; ../../$T shaders 2>&1 | tail -n 9)
export XDG_RUNTIME_DIR=/tmp
for b in m n; do rm -rf /tmp/water-optics/q$b; /tmp/water-optics/waters-$b /tmp/water-optics/q$b small line-lights-32,under-lights-32,coastal-lamps,eye-coastal-above,eye-glacial-line,sink-low; done
cd /tmp/water-optics; for f in qn/*.png; do echo "$(basename $f) differ: $(compare -metric AE qm/$(basename $f) $f null: 2>&1)"; done
echo B19DONE
