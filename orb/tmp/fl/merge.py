import re
p='crates/og-render-data/src/particles/cpu.rs'
s=open(p).read()
s=re.sub(r'<<<<<<< HEAD\n(.*?)=======\n.*?>>>>>>> [^\n]*\n',r'\1',s,flags=re.S)
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
r('''    /// The shapes a renderer knows.
    Shapes(&'a [SceneCollider]),
''','''    /// The shapes a renderer knows, and how those that move do.
    Shapes(&'a [SceneCollider], &'a [ColliderMotion]),
''')
open(p,'w').write(s)
