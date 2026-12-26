#!/bin/bash
# lean.sh <og> <node> <dump dir> <seconds> [every]
export OG_CAPTURE_TIMEOUT=3000 VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json XDG_RUNTIME_DIR=/tmp OG_GFX_BACKEND=vulkan
export OG_FLUID_SOLO=${SOLO:-240}
export OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine OG_NATIVE_ADDON=$2 OG_FLUID_DUMP=$3 OG_FLUID_DUMP_EVERY=${5:-6}
rm -rf "$3" "$3.out"; mkdir -p "$3"
cd /tmp/world-lean && exec timeout 3000 "$1" render . --no-check --size 160x90 --fps 30 --to "$4" --frames png --out "$3.out" --commands '0.0:pool'
