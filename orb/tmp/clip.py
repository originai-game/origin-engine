import sys
d,r=sys.argv[1],sys.argv[2]
s=open(d).read()
s=s.replace("        for i in 0..mesh.len() {\n            let size = mesh.size(i);","        for (i, held) in held.iter_mut().enumerate() {\n            let size = mesh.size(i);",1)
assert "for (i, held) in held.iter_mut()" in s
assert s.count("                held[i] = true;")==2
s=s.replace("                held[i] = true;","                *held = true;")
assert "[(usize, f32, Vec2)]" in s
s=s.replace("Vec<(usize, f32, Vec2)>","Vec<Share>").replace("&[(usize, f32, Vec2)]","&[Share]")
s=s.replace("/// One cell as the water over it is read.","/// A cell that reads at a point, how it weighs in and how that changes there.\npub(super) type Share = (usize, f32, Vec2);\n\n/// One cell as the water over it is read.",1)
open(d,'w').write(s)
s=open(r).read()
s=s.replace("Option<(usize, Vec<(usize, f32, Vec2)>)>","Option<(usize, Vec<channel::Share>)>"); open(r,'w').write(s)
