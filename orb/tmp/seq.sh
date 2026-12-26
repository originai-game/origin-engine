#!/bin/bash
python3 -I - "$1" <<"E"
import sys
p=sys.argv[1]; L=[l for l in open(p) if l.strip() and not l.startswith("#")]
tmp=[l for l in L if "tmp landing" in l][0]; L=[l for l in L if l!=tmp and "Hold the fern test" not in l]
k=[i for i,l in enumerate(L) if "Land a fall where the water" in l][0]
L.insert(k+1,"fixup "+tmp.split(" ",1)[1]); open(p,"w").writelines(L)
E
