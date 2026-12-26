# sw.sh <name> <commands> [subfile]: lab-s on the software adapter, out in /tmp/sw/<name>
cd /tmp/fl/${LAB:-lab-s}; . /home/user/workspace/repo/.agents/environment; mkdir -p /tmp/sw/$1
export OG_NATIVE_ADDON=/tmp/fl/fd.node OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine OG_RENDERER=software XDG_RUNTIME_DIR=/tmp
[ -n "$3" ] && export OG_SUB=$3
s=$(date +%s); timeout 900 /tmp/fl/og-fd run . --no-check --headless --seed 5381 --size ${SIZE:-960x540} --out /tmp/sw/$1 --commands "$2" --json > /tmp/sw/$1.json 2> /tmp/sw/$1.err; echo "$? $(( $(date +%s)-s )) s" > /tmp/sw/$1.done
