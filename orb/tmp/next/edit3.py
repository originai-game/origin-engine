p='/tmp/next/channel.rs'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)>=1,a
    s=s.replace(a,b,n)
r("""        lower.initial_depth = gather(&mut lower.grid, &lower.mesh, &lower.initial_depth);
""","""        lower.initial_depth = gather(&mut lower.grid, &lower.mesh, &lower.initial_depth);
        for (j, _) in &mut lower.inlet {
            *j = lower.grid.owner(*j);
        }
""")
s=s.replace(".still.is_none()",".grid.rests()==false").replace(".still.is_some()",".grid.rests()")
open(p,'w').write(s)
p='/tmp/next/shallow.rs'
s=open(p).read()
s=s.replace("    #[cfg(test)]\n    pub(super) fn count_faces","    #[cfg(test)]\n    pub(super) fn rests(&self) -> bool {\n        !self.moved.contains(&true)\n    }\n\n    #[cfg(test)]\n    pub(super) fn count_faces",1)
open(p,'w').write(s)
