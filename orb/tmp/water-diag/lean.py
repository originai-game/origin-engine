p='/tmp/world-lean/src/valley.ts'; s=open(p).read()
a="  must(w.insert(water,og.TerrainWater,{terrain:ground,riverMedium:'glacial'}));\n"
assert s.count(a)==1
s=s.replace(a,a+"  if(columns>0)return;\n")
for k in ("  must(w.insert(ground,og.GroundCover,","  must(w.insert(ground,og.CoverBlades,"):
    i=s.index(k); j=s.index("\n",i); s=s[:i]+s[j+1:]
open(p,'w').write(s)
p='/tmp/world-lean/src/main.ts'; s=open(p).read()
i=s.index("    const box=must(og.render.boxGeometry"); j=s.index("    valley(w);\n")
s=s[:i]+s[j:]
s=s.replace("'high'","'low'")
open(p,'w').write(s)
