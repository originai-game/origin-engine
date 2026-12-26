cd /home/user/workspace/repo
W=crates/og-worldgen/src/terrain/water.rs; cp $W /tmp/keep.water.rs
python3 -I - <<'P'
p='/home/user/workspace/repo/crates/og-worldgen/src/terrain/water.rs'; s=open(p).read()
a='''                    if Some(s.stretch) != stretch {
                        continue;
                    }
                    let c = channel'''
assert a in s; open(p,'w').write(s.replace(a,'                    let c = channel'))
P
bash /tmp/fast.sh cargo test --release -p og-worldgen --lib -- a_falls_pool; grep -E "test result|panicked|left|right" -A1 /tmp/sh.log > /tmp/w2.log
cp /tmp/keep.water.rs $W; echo REVERTED >> /tmp/w2.log
: > /tmp/dumpbed.log; mkdir -p /tmp/fw-old; cp /tmp/fw-dump/view*.ppm /tmp/fw-old/
sed 's/^cd \/tmp\/fallw.*$/cp target\/release\/og \/tmp\/og-rd; cp target\/release\/libog_host_node.so \/tmp\/w-rd.node; echo DVDONE >> \/tmp\/sh.log/' /tmp/dumpbed.sh > /tmp/db2.sh
sed -i 's/> \/tmp\/dumpbed.log/>> \/tmp\/w2.log/' /tmp/db2.sh
bash /tmp/db2.sh; bash /tmp/dump2.sh; echo W2DONE >> /tmp/w2.log
