# bis.sh <tree> <tgz> [nodiag]: a copy of rel at another commit, with the river diagnostics, built and linked as tree.
export HOME=/root PATH=/root/.cargo/bin:/root/.local/bin:/root/.bun/bin:$PATH; t=/work/$1
[ -d $t ] || cp -r /work/rel $t; x=$(mktemp -d); tar xzf /work/repo/scratch-room/$2 -C $x
[ -n "$3" ] || python3 -I /work/repo/scratch-room/diag/patch.py $x
rsync -rlpc $x/ $t/; rm -rf $x; cd $t
bash scripts/gen-api.sh > /tmp/gen-$1.log 2>&1 || tail -3 /tmp/gen-$1.log
sh packages/engine/scripts/build.sh --iterate > /work/build-$1.log 2>&1; echo $1 build $?; grep -A9 '^error' /work/build-$1.log | head -40; tail -2 /work/build-$1.log
ln -sfn $t /work/tree/$1
