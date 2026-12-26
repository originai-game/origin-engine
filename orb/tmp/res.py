import re
R='/home/user/workspace/repo/crates/'
def go(p,fix):
    s=open(R+p).read(); n=[0]
    def f(m):
        n[0]+=1; return fix(n[0],m[1],m[2])
    s=re.sub(r'<<<<<<< [^\n]*\n(.*?)=======\n(.*?)>>>>>>> [^\n]*\n',f,s,flags=re.S)
    assert '<<<<' not in s; open(R+p,'w').write(s); print(p,n[0])
go('og-generation/src/terrain.rs',lambda n,a,b:a+'                            p.flow,\n')
def rec(n,a,b):
    if n==1: return a.replace('; 13]','; 14]').replace('"rise_1",','"rise_1", "flow",')
    if n==2: return a+'            flow: f(row[13]),\n'
    return a.replace('b.rise,','b.rise, p.flow,')
go('og-worldgen/src/terrain/recipe.rs',rec)
def wat(n,a,b):
    fl=''.join(re.findall(r'(?:^ *//[^\n]*\n)*^ *(?:pub )?flow: [^\n]*\n',b,flags=re.M))
    assert fl,(n,b)
    if 'impl RiverPoint' in a:
        return a.replace('    pub banks: [Bank; 2],\n','    pub banks: [Bank; 2],\n'+fl,1)
    return a+fl
go('og-worldgen/src/terrain/water.rs',wat)
