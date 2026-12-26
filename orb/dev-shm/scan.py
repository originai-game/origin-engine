import re,sys
pats={'pem':rb'-----BEGIN [A-Z ]*PRIVATE KEY','gh':rb'\bgh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,}','aws':rb'\bAKIA[0-9A-Z]{16}\b','sk':rb'\bsk-[A-Za-z0-9_-]{20,}','slack':rb'xox[abprs]-[A-Za-z0-9-]{10,}','jwt':rb'\beyJ[A-Za-z0-9_-]{15,}\.[A-Za-z0-9_-]{15,}\.','bearer':rb'(?i)bearer\s+[A-Za-z0-9._-]{20,}','urlcred':rb'https?://[^/\s:@"\'`]+:[^/\s:@"\'`$]{6,}@','assign':rb'(?i)(api[_-]?key|secret|token|passw(or)?d|DEVELOPMENT_KEY)["\']?\s*[:=]\s*["\'][A-Za-z0-9_\-/+]{16,}["\']','signed':rb'(?i)(X-Amz-Signature|[?&]sig(nature)?)=[A-Za-z0-9%]{16,}','og':rb'\bog_(live|dev|sk)[A-Za-z0-9_]{10,}'}
def scan(name,b):
    for k,p in pats.items():
        for m in re.finditer(p,b): print('HIT',k,name,'offset',m.start(),'len',len(m.group()),repr(m.group()[:12]))
for p in open(sys.argv[1]).read().split('\n'):
    if p: scan(p,open(p,'rb').read())
