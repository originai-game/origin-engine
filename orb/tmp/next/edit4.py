p='/home/user/workspace/repo/crates/og-env/src/river/shallow.rs'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)>=1,a
    s=s.replace(a,b,n)
r("""//! `drag = g S h / u²`.
""","""//! `drag = g S h / u²`. A film is held by the water's own thickness besides,
//! `3 ν u / h` (Nusselt): microns of it would run as fast as a jet else.
""")
r("""/// Cells that wake and rest together""","""/// Three times the kinematic viscosity of water at 10 °C (m²/s).
const VISCOUS: f32 = 3.0 * 1.3e-6;

/// Cells that wake and rest together""")
r("""                drag * cell.momentum.length() / (cell.depth * cell.depth) * cell.momentum
""","""                (drag * cell.momentum.length() + VISCOUS) / (cell.depth * cell.depth)
                    * cell.momentum
""")
r("""                let hold = 4.0 * sub_dt * drag * momentum.length() / (cell.depth * cell.depth);
                momentum * (2.0 / (1.0 + (1.0 + hold).sqrt()))
""","""                let over = sub_dt / (cell.depth * cell.depth);
                let thick = 1.0 + over * VISCOUS;
                let rough = over * drag * momentum.length();
                momentum * (2.0 / (thick + (thick * thick + 4.0 * rough).sqrt()))
""")
open(p,'w').write(s)
