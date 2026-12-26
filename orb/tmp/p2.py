p='crates/og-env/src/river.rs'; s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r("""    fn edges(&self, bed: &dyn Fn(Vec3) -> f32) -> Beside {
""","""    fn edges(&self, bed: &dyn Fn(Vec3) -> f32) -> Beside {
        let lips: Vec<usize> = self.falls().iter().map(|f| f.point).collect();
""")
r("""                let half = 0.5 * (self.widths[i] + (self.widths[i + 1] - self.widths[i]) * t);
                rows.push([-1.0, 1.0].map(|side| {
                    BESIDE.map(|out| {
                        let off = right * (side * out * half);
                        bed(p + Vec3::new(off.x, 0.0, off.y)) - self.points[0].y
                    })
                }));
""","""                let half = 0.5 * (self.widths[i] + (self.widths[i + 1] - self.widths[i]) * t);
                // Ground sampled too coarsely for the edge of a cliff starts
                // down it before the lip (channel.rs). As steep as a fall to
                // there, it is the wall under the lip, not ground beside.
                let lip = lips.get(lips.partition_point(|&lip| lip <= i));
                let left = lip.map_or(f32::INFINITY, |&lip| {
                    (self.along[lip] - self.along[i]) as f32 - t * run
                });
                rows.push([-1.0, 1.0].map(|side| {
                    BESIDE.map(|out| {
                        let off = right * (side * out * half);
                        let ground = bed(p + Vec3::new(off.x, 0.0, off.y));
                        let wall = p.y - ground > left.max(FALL_DROP);
                        if wall { p.y } else { ground } - self.points[0].y
                    })
                }));
""")
open(p,'w').write(s)
p='crates/og-env/src/river/channel.rs'; s=open(p).read()
r("""/// starts down it before the lip. The pool still leaves over the lip.
""","""/// starts down it before the lip. The pool still leaves over the lip, and what
/// stands beside it there is its bank, not the wall.
""")
r("""            .fold(0., f32::max)
    };
    let (sharp, rounded) = (over(0.), over(8.));
    assert!(rounded < 1.25 * sharp, "{rounded} over {sharp}");
""","""            .fold(0., f32::max);
        let beside = [36., 39.5].map(|x| river.ground_beside(Vec2::new(x, 7.), 0..1).unwrap());
        (most, beside)
    };
    let ((sharp, _), (rounded, [above, lip])) = (over(0.), over(8.));
    assert!(rounded < 1.25 * sharp, "{rounded} over {sharp}");
    // Lower ground beside it farther off than it is low is ground.
    assert!((above - 5.33).abs() < 0.1 && lip == 9., "{above} {lip}");
""")
r("""        (0..600)
            .map(|_| {
                river.advance(1. / 60.);
                river.outflow(1).unwrap().0
            })
            .fold(""","""        let most = (0..600)
            .map(|_| {
                river.advance(1. / 60.);
                river.outflow(1).unwrap().0
            })
            .fold(""")
open(p,'w').write(s)
