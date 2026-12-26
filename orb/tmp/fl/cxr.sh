. /tmp/fl/pf-env.sh; export PF_DIST=/tmp/fl/cxr PF_SCRIPT='{"script":"0:bridge","shots":[{"name":"bridge","tick":2}],"size":"160x90"}'
timeout 240 bun /tmp/fl/pfpack/packages/engine/tests/web/pf.js --project tmp/fl/lab-w3 --playtest x --out /tmp/fl/pfr --tier compat > /tmp/fl/pfr/local.log 2>&1; echo EXIT $? >> /tmp/fl/pfr/local.log
