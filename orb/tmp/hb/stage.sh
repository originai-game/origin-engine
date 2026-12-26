exec > /tmp/hb/stage.log 2>&1; rm -f /tmp/hb/staged; . /home/user/workspace/repo/.agents/environment
S(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-w /tmp/fl/w.node $3 2>&1 | grep -vE "wrote" | cut -c1-300 | tail -15; }
S /tmp/fl/lab-h h3 /tmp/fl/v-h3.sh; S /tmp/fl/lab-b b-new /tmp/fl/v-b.sh
old=$(cat /tmp/rtx/h-old/build-id); n=$(cat /tmp/rtx/b-new/build-id); cd /tmp/rtx; rm -rf b-old; cp -r b-new b-old; cp h-old/addon.node h-old/build-id b-old/; grep -rl $n b-old/engine | xargs -r sed -i "s/$n/$old/g"; tar czf b-old.tar.gz -C b-old .
ls -la h3.tar.gz b-new.tar.gz b-old.tar.gz; echo d > /tmp/hb/staged
