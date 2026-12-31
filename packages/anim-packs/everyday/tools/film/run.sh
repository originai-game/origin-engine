#!/bin/bash
set -eu; cd "$(dirname "$0")"; command -v xz >/dev/null || (python3 - <<'P'
import lzma,shutil
for n in ('host.node','bun'): shutil.copyfileobj(lzma.open(n+'.xz'),open(n,'wb'))
P
)
[ -e host.node ] || xz -dk host.node.xz; [ -e bun ] || xz -dk bun.xz; chmod +x bun; export PATH=$PWD:$PATH
(nvidia-smi -L; ls /etc/vulkan/icd.d /usr/share/vulkan/icd.d; ldd host.node | grep -i "not found") 2>&1 | head || true
go(){ ./film.sh "$@" > $GPU_JOB_OUTPUT_DIR/$2.log 2>&1 || tail -30 $GPU_JOB_OUTPUT_DIR/$2.log; }
for r in runA runB runC; do for v in side three; do go $v $r-$v RUNS=1 LEN=11.4 RUN=$r; done; done
go side dash-side SOLO=dash LEN=1.7; go side brake-side SOLO=brake LEN=2.6
cp out/*.mp4 $GPU_JOB_OUTPUT_DIR/ || true; ls -la out $GPU_JOB_OUTPUT_DIR
