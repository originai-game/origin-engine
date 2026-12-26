p='/tmp/next/shallow.rs'
s=open(p).read()
a=s.index("    /// What pours into cells from above from now on"); b=s.index("    /// The blocks near those `from`, in order.")
s=s[:a]+"""    /// What pours into cells from above from now on: (cell, m³/s, m⁴/s²).
    pub(super) fn pour(&mut self, into: impl Iterator<Item = (usize, f32, Vec2)>) {
        let pours: Vec<_> = into
            .map(|(i, depth, momentum)| (i as u32, Change { depth, momentum }))
            .collect();
        if pours == self.pours {
            return;
        }
        for (i, _) in std::mem::replace(&mut self.pours, pours.clone())
            .into_iter()
            .chain(pours)
        {
            self.wake(i as usize);
        }
    }

"""+s[b:]
# tests: step returns only the transfer
s=s.replace("let (out, _) = grid.step(0.01, 9.81);","let out = grid.step(0.01, 9.81);")
s=s.replace("        assert_eq!(grid, before);\n        grid.cells[0].depth = 2.0;\n","        assert_eq!(grid.cells, before.cells);\n        grid.cells[0].depth = 2.0;\n        grid.wake(0);\n")
s=s.replace("        assert_eq!(grid, before);","        assert_eq!(grid.cells, before.cells);")
open(p,'w').write(s)
p='/tmp/next/channel.rs'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)>=1,a
    s=s.replace(a,b,n)
r("""    pub(super) discharge: Option<f32>,
    /// What a tick that moved nothing took and gave: so does the next.
    pub(super) still: Option<(f32, Transfer)>,
""","""    pub(super) discharge: Option<f32>,
""")
r("            discharge: None,\n            still: None,\n","            discharge: None,\n")
a=s.index("        if incoming.volume > 0.0 {\n            for &(i, weight)"); b=s.index("        if self.flight_time == 0.0 {\n            return Transfer::default();")
s=s[:a]+"""        let pours = if incoming.volume > 0.0 {
            &self.inlet[..]
        } else {
            &[]
        };
        self.grid.pour(pours.iter().map(|&(i, weight)| {
            let share = weight / dt;
            (
                self.owners[i],
                incoming.volume * share,
                incoming.momentum * share,
            )
        }));
        let out = self.grid.step(dt, 9.81);
"""+s[b:]
r("                self.owners[i],\n","                i,\n")
r("""        self.still = None;
        let grid = &mut self.grid;""","""        let grid = &mut self.grid;""")
r("                grid.cells[i].momentum += impulse * (w / weight) / area;","                grid.cells[i].momentum += impulse * (w / weight) / area;\n                grid.wake(i);")
open(p,'w').write(s)
