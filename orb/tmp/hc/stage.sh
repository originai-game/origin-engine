exec > /tmp/hc/stage.log 2>&1; rm -f /tmp/hc/staged; . /home/user/workspace/repo/.agents/environment; cd /tmp/rtx
S(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-w /tmp/fl/w.node /tmp/fl/v-all2.sh 2>&1 | grep -vE wrote | cut -c1-300 | tail -8; }
S /tmp/fl/lab-h c1; S /tmp/fl/lab-l c2; S /tmp/fl/lab-b c3
rm -rf c-new c-old; cp -r c1 c-new
for k in 2 3; do mkdir -p c-new/w$k; cp -r c$k/engine c$k/labs c-new/w$k/; done; rm -rf c-new/w3/labs/world/cooked
tar czf c-new.tar.gz -C c-new .
cp -r c-new c-old; old=$(cat h-old/build-id); n=$(cat c-new/build-id); echo "$old $n"; cp ${OLD:-b-old}/addon.node ${OLD:-b-old}/build-id c-old/
grep -rl $n c-old --include=*.js --include=*.ts | xargs -r sed -i "s/$n/$(cat c-old/build-id)/g"; tar czf c-old.tar.gz -C c-old .
ls -la c-new.tar.gz c-old.tar.gz; echo d > /tmp/hc/staged
