cd /home/user/workspace/repo; . .agents/environment
b=/tmp/rtx/ab2; rm -rf $b $b.tar.gz; mkdir -p $b
cargo test -q -j 16 -p og-render --test tests --no-run --message-format json 2>/dev/null | grep -o '"executable":"[^"]*tests-[^"]*"' | tail -1 | cut -d'"' -f4 | xargs -I{} strip -o $b/new {}
sed 's/for v in old new old2/for v in new/; s/ old new$/ new/' /tmp/rtx/ab/job.sh > $b/job.sh; chmod +x $b/job.sh; tar czf $b.tar.gz -C $b .; ls -la $b.tar.gz; echo AB2
bash /tmp/both.sh f3 > /tmp/f3.out 2>&1; cat /tmp/f3.out
