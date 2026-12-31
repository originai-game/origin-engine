#!/bin/bash
cd /home/user/stride; rm -f /tmp/w/s.* /tmp/w/u.*
mk(){ python3 -c "
import random,json,math;r=random.Random($1);t=.5;p=[[0,0,0]];h=0
while t<15:
    v=r.choice([0,1.4,1.4,3.6]);h=h if r.random()<.5 else h+r.choice([-1,1])*r.choice([.4,1.57,3.14]);p.append([round(t,2),v,h]);t+=r.choice([.12,.25,.4,.8,1.5,2.5])
print(json.dumps(p))"; }
for h in 60 30; do for b in 1 2; do for i in 1 2 3 4; do n=$((b*4-4+i)); HZ=$h PLAN="$(mk $n)" LEN=15 ./playfilm.sh style side > /tmp/w/s.$h.$n 2>&1 & HZ=$h LOCK=0 PLAN="$(mk $n)" LEN=15 ./playfilm.sh style side > /tmp/w/u.$h.$n 2>&1 & done; wait; done; py/bin/python stress.py $h /tmp/w/s.$h.*; done
