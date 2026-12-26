import re
def sub(p,pairs):
    s=open(p).read()
    for a,b in pairs:
        assert s.count(a)==1,(p,s.count(a),a[:80])
        s=s.replace(a,b)
    open(p,'w').write(s)
sub('crates/og-env/src/river.rs',[
('''    /// Whether there is water. Where there is none `level` is the ground's.
    pub wet: bool,
''','''    /// The ground's height where there is no water (`level` is then no
    /// higher than it, or the course's), None where there is.
    pub dry: Option<f32>,
'''),
('                wet: true,\n','                dry: None,\n'),
])
s=open('crates/og-env/src/river/channel.rs').read()
a=s.index("        water.wet = weight > 0.0"); b=s.index("        if weight > 0.0 {",a)
s=s[:a]+'''        if self.terrain && weight == 0.0 {
            let ground = if total > 0.0 {
                datum + ground / total
            } else {
                water.level
            };
            water.dry = Some(ground);
            water.level = water.level.min(ground);
            water.depth = 0.0;
            water.velocity = Vec2::ZERO;
        }
'''+s[b:]
s=s.replace("assert!(!rock.wet && rock.level > 6.9);","assert!(rock.dry.unwrap() > 6.9 && rock.level <= 5.);")
open('crates/og-env/src/river/channel.rs','w').write(s)
p='crates/og-render/src/systems/water/river.rs'
s=open(p).read()
s=s.replace("ground[k] = water.filter(|water| !water.wet).map(|water| water.level);","ground[k] = water.and_then(|water| water.dry);")
s=s.replace("|water| water.wet","|water| water.dry.is_none()")
open(p,'w').write(s)
for p in ['crates/og-render/src/systems/water/shore.rs','crates/og-render/src/systems/water/fall/fluid.rs']:
    s=open(p).read(); s=s.replace("water.wet.then","water.dry.is_none().then").replace("|water| water.wet","|water| water.dry.is_none()"); open(p,'w').write(s)
