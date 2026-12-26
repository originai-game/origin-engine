import re
p='crates/og-env/src/river/channel.rs'
s=open(p).read()
s=re.sub(r"<<<<<<< Updated upstream\n(                grid\.cells\[i\]\.bed = .*?\n)=======\n>>>>>>> Stashed changes\n",r"\1",s,flags=re.S)
m=re.search(r"<<<<<<< Updated upstream\n(.*?)=======\n(.*?)>>>>>>> Stashed changes\n",s,re.S)
up,mine=m.group(1),m.group(2)
up=up.replace("let cell = cells[i];","let cell = self.water(i);")
s=s[:m.start()]+mine+"    }\n\n"+up+s[m.end():]
a=s.index("                // Terrain channels solve the entire stage."); b=s.index("                grad_weight += grad;")
s=s[:a]+'''                total += w;
                column += w * cell.depth;
                velocity += w * cell.velocity();
                // Terrain channels solve the entire stage. Adding only a
                // depth correction to the analytic centreline reintroduces
                // its straight steps between cells, even in a level pool.
                let dh = if self.terrain {
                    let Some(stage) = self.stage(i) else { continue };
                    stage
                } else {
                    cell.depth - depth
                };
'''+s[b:]
open(p,'w').write(s)
