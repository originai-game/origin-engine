cd /home/user/workspace/repo; . .agents/environment
git apply -R /tmp/copy.patch && bash /tmp/both.sh f0 > /tmp/f0.out 2>&1
git apply /tmp/copy.patch && bash /tmp/both.sh f2 > /tmp/f2.out 2>&1
git diff --stat; echo BUILT
