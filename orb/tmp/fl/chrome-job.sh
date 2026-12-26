#!/bin/bash
out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1
nvidia-smi; here=$PWD
which unzip curl || apt-get update -qq
export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq unzip curl libnss3 libnspr4 libatk1.0-0 libatk-bridge2.0-0 libdbus-1-3 libcups2 libxkbcommon0 libasound2 libgbm1 libcairo2 libpango-1.0-0 libxcomposite1 libxdamage1 libxfixes3 libxrandr2 libatspi2.0-0 libx11-6 libxext6 libvulkan1 | tail -2 || apt-get install -y -qq libasound2t64
curl -fsSL --retry 3 -o /tmp/dl.tgz https://registry.npmjs.org/@oven/bun-linux-x64/-/bun-linux-x64-1.4.5.tgz && echo "0c72edca57b0cbf0a07a242daf0ea8ea96711827f042b80a1c383ce1cc51c771  /tmp/dl.tgz" | sha256sum -c && tar xzf /tmp/dl.tgz -C /tmp package/bin/bun
curl -fsSL --retry 3 -o /tmp/c.zip https://storage.googleapis.com/chrome-for-testing-public/157.0.8103.78/linux64/chrome-linux64.zip && echo "9223832977a13db3646201b1341c1f9cf08afa3ceae92540116d7b0c062364fb  /tmp/c.zip" | sha256sum -c && unzip -q /tmp/c.zip -d /tmp/chr
ldd /tmp/chr/chrome-linux64/chrome | grep "not found"
export OG_WEB_GPU=nvidia
export PF_SCRIPT='{"script":"0.02:bridge;2.02:crest;4.02:shore","shots":[{"name":"bridge","tick":120},{"name":"crest","tick":240},{"name":"shore","tick":360}],"size":"1280x720"}'
export PF_STARTUP='{"profile":"3d","seed":5381,"tick":60}'
r(){ PF_DIST=$here/$2 timeout 300 /tmp/package/bin/bun packages/engine/tests/web/pf.js --project lab --playtest x --chrome /tmp/chr/chrome-linux64/chrome --out "$out/$1" $3 > "$out/$1.log" 2>&1; echo "$1 $?" >> "$out/codes.txt"; }
r core cx; r tier cx "--tier compat"; r device cxr "--tier compat"
exit 0
