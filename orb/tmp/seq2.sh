#!/bin/bash
python3 -I - "$1" <<"E"
import sys
p=sys.argv[1]; L=[l for l in open(p) if l.strip() and not l.startswith("#")]
dry=[l for l in L if "Dry the wall under" in l][0]; L.remove(dry)
k=[i for i,l in enumerate(L) if "Keep a river's bed wet" in l][0]
L[k]=dry+"fixup -C "+L[k].split(" ",1)[1]
k=[i for i,l in enumerate(L) if "Land a fall where" in l][0]
L.insert(k+1,"exec git commit -q --amend -F /tmp/m1.txt\n")
open(p,"w").writelines(L)
E
