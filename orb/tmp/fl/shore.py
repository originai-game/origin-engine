f='crates/og-env/src/river/channel.rs'
s=open(f).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r("""const FILM: f32 = 1e-3;
""","""const FILM: f32 = 1e-3;

/// How much of a surface of its own a column of `depth` has. It comes and goes
/// over a few films: all at once, a bank that drained would jump to what
/// stands beside it.
fn surfaced(depth: f32) -> f32 {
    ((depth - FILM) / (3.0 * FILM)).clamp(0.0, 1.0)
}
""")
r("""    /// The surface over the reach's datum on terrain, elsewhere over the
    /// course's own. None on ground with no water near.
    rise: Option<f32>,
""","""    /// The surface over the reach's datum on terrain, elsewhere over the
    /// course's own, and how much of one it is: 0 on ground with no water
    /// near.
    rise: (f32, f32),
""")
r("covers what of it is lower. None where no water is near.\n    fn stage(&self, i: usize) -> Option<f32> {","covers what of it is lower. With it how much of a surface it is, 0 where\n    /// no water is near.\n    fn stage(&self, i: usize) -> (f32, f32) {")
i=s.index("        if cell.depth > FILM {\n            return Some("); j=s.index("    /// What cell `i` reads as.",i)
s=s[:i]+"""        let level = cell.bed + cell.depth;
        let own = surfaced(cell.depth);
        if own == 1.0 {
            return (level, 1.0);
        }
        let (mut sum, mut wet) = (0.0, 0.0);
        for j in self.mesh.beside(i, 8) {
            let near = cells[j];
            let share = surfaced(near.depth);
            sum += share * (near.bed + near.depth);
            wet += share;
        }
        if wet == 0.0 {
            return (level, own);
        }
        let most = if self.grid.is_wall(i) {
            f32::INFINITY
        } else {
            level
        };
        let beside = (1.0 - own) * wet.min(1.0);
        let share = own + beside;
        (
            (own * level + beside * (sum / wet).min(most)) / share,
            share,
        )
    }

"""+s[j:]
r("                Some(cell.depth - self.initial_depth[i])","                (cell.depth - self.initial_depth[i], 1.0)")
r("""            let Some(dh) = cell.rise else { continue };
            grad_weight += grad;
            grad_rise += grad * dh;
            weight += w;
            rise += w * dh;
""","""            let (dh, share) = cell.rise;
            grad_weight += grad * share;
            grad_rise += grad * share * dh;
            weight += w * share;
            rise += w * share * dh;
""")
if "worst appearing" in s:
    r("""                *was = now;
            }
            if tick % 1350""","""                if tick > 1 && b <= 0.0 && a > gone.0 { gone = (a, format!("t{tick} {p} {a:.4}->{b:.4}")); }
                *was = now;
            }
            if tick % 1350""")
    r("        let mut appear = (0f32, String::new());\n","        let mut appear = (0f32, String::new());\n        let mut gone = (0f32, String::new());\n")
    r("worst appearing {:.4} {}\", worst.0, worst.1, appear.0, appear.1);","worst appearing {:.4} {}\\n{phase} worst vanishing {:.4} {}\", worst.0, worst.1, appear.0, appear.1, gone.0, gone.1);")
open(f,'w').write(s)
