import math
S=[list(map(float,l.split()[1:])) for l in open('/tmp/fw-dump3/1.txt')]
for k in range(326,352): print(k,[round(v,2) for v in S[k][:3]],'w',S[k][3],'d',round(S[k][6],2))
