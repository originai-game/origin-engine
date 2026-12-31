#!/bin/bash
set -eu; cd "$(dirname "$0")"; command -v xz >/dev/null || (python3 - <<'P'
import lzma,shutil
for n in ('host.node','bun'): shutil.copyfileobj(lzma.open(n+'.xz'),open(n,'wb'))
P
)
[ -e host.node ] || xz -dk host.node.xz; [ -e bun ] || xz -dk bun.xz; chmod +x bun; export PATH=$PWD:$PATH
(nvidia-smi -L; ls /etc/vulkan/icd.d /usr/share/vulkan/icd.d; ldd host.node | grep -i "not found") 2>&1 | head || true
go(){ ./film.sh "$@" > $GPU_JOB_OUTPUT_DIR/$2.log 2>&1 || tail -30 $GPU_JOB_OUTPUT_DIR/$2.log; }
for l in 0 1; do go three three-$l LOCK=$l; go side side-$l LOCK=$l; done
go side walk-neutral STEADY=1.4 LEN=5; go side walk-brisk STEADY=1.4 LEN=5 WALK=brisk
cp out/*.mp4 $GPU_JOB_OUTPUT_DIR/ || true; ls -la out $GPU_JOB_OUTPUT_DIR
