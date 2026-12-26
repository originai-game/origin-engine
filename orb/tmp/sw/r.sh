# r.sh <bundle> <out> <commands>
cd /tmp/sw/$1; at=$PWD/labs/world
export XDG_RUNTIME_DIR=/tmp OG_RENDERER=${REN:-software} VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json OG_GFX_BACKEND=vulkan OG_NATIVE_ADDON=$PWD/addon.node OG_ENGINE_BUILD=$(cat build-id)
export OG_PRELOADED_PROJECT_JSON="$(sed "s#@ROOT@#$at#g" $at/project.json)" OG_PRELOADED_STRINGS_JSON="$(sed "s#@ROOT@#$at#g" $at/strings.json)"
mkdir -p /tmp/sw/$2
timeout 900 /usr/local/bin/bun engine/src/node/run.js --entry $PWD/engine/src/node/world.js --root $at --seed 5381 --size ${SIZE:-960x540} --out /tmp/sw/$2 --commands "$3" --json > /tmp/sw/$2.json 2> /tmp/sw/$2.err; echo "exit $?" >> /tmp/sw/$2.err
