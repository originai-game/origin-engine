# ribbon-run.sh TAG OUT: world-study's views on lavapipe, small, with the refresh times on stderr
export OG_CAPTURE_TIMEOUT=3000 VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json XDG_RUNTIME_DIR=/tmp OG_GFX_BACKEND=vulkan
export OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine OG_NATIVE_ADDON=/tmp/w-$1.node
cd /tmp/world-study; rm -rf $2 $2.err
timeout 1500 /tmp/og-$1 render . --no-check --seed 5381 --size 160x90 --fps 30 --to 2 --frames jpg --out $2 --commands '0.0:pass;0.5:ledge;1.0:falls;1.5:shoal' > $2.log 2> $2.err; echo "$1 exit $?" >> $2.err
