cd /tmp/fallw; . /home/user/workspace/repo/.agents/environment
WF_LOG=1 OG_NATIVE_ADDON=/tmp/w-diag.node OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine timeout 1500 /tmp/og-diag run . --no-check --headless --seed 5381 --size 160x90 --out /tmp/wfd/out --commands "0.1:screenshot:a.png;0.12:quit" --json > /tmp/wfd/run.json 2> /tmp/wfd/run.err
echo "EXIT $?" >> /tmp/wfd/run.err
