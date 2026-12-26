f='crates/og-env/src/river/channel.rs'
s=open(f).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r("""        let mut grad_weight = Vec2::ZERO;
        let mut grad_rise = Vec2::ZERO;
        let mut velocity""","""        let mut grad_total = Vec2::ZERO;
        let mut grad_ground = Vec2::ZERO;
        let mut grad_weight = Vec2::ZERO;
        let mut grad_rise = Vec2::ZERO;
        let mut velocity""")
r("""            ground += w * cell.bed;
""","""            ground += w * cell.bed;
            grad_total += grad;
            grad_ground += grad * cell.bed;
""")
r("""            water.slope += (grad_rise - grad_weight * (rise / weight)) / weight;
""","""            let rise = rise / weight;
            water.slope += (grad_rise - grad_weight * rise) / weight;
            // Away from the water the surface goes down to the ground as less
            // of what is read has any, and is gone where nothing has.
            let (share, ground) = (weight / total, ground / total);
            if self.terrain && share < 1.0 && ground < rise {
                let grad_share = (grad_weight - grad_total * share) / total;
                let grad_ground = (grad_ground - grad_total * ground) / total;
                water.level = datum + ground + share * (rise - ground);
                water.slope = water.slope * share
                    + grad_ground * (1.0 - share)
                    + grad_share * (rise - ground);
            }
""")
open(f,'w').write(s)
