f='/home/user/workspace/repo/crates/og-env/src/river/channel.rs'
s=open(f).read()
i=s.index('        // The bed that keeps that water at the course\'s level: it takes what\n')
j=s.index('        // Advance two transverse characteristic crossings.',i)
s=s[:i]+'''        // The bed that keeps that water at the course's level: it takes what
        // the course's fall gives, segment by segment, and what is left once
        // the rocks, the banks and the cells have had theirs. That is found
        // over a few stretches together: what one end of a stretch takes too
        // much of the next has too little of, most where the cells change size.
        let mut falls = vec![[0.0f32; 2]; b - a];
        let mut left = vec![[0.0f32; 2]; count];
        for (i, pull) in grid.pull(9.81).into_iter().enumerate() {
            if grid.accepts_impulse(i) {
                let at = within[i];
                let along = tangent(at);
                let cell = grid.cells[i];
                let u = cell.velocity();
                let run = (river.points[at + 1] - river.points[at]).xz().length();
                let slope = (river.points[at].y - river.points[at + 1].y) / run;
                let fall = 9.81 * slope * cell.depth * grid.area(i);
                let square = u.length() * u.dot(along) * grid.area(i);
                falls[at - a][0] += fall;
                falls[at - a][1] += square;
                left[stretch[at - a]][0] += pull.dot(along) - fall;
                left[stretch[at - a]][1] += square;
            }
        }
        let share = |[pull, square]: [f32; 2]| if square > 0.0 { pull / square } else { 0.0 };
        let left: Vec<f32> = (0..count)
            .map(|k| {
                let near = k.saturating_sub(SHARED)..(k + SHARED + 1).min(count);
                share(near.fold([0.0; 2], |sum, j| {
                    let weight = (SHARED + 1 - k.abs_diff(j)) as f32;
                    [0, 1].map(|n| sum[n] + weight * left[j][n])
                }))
            })
            .collect();
        grid.set_drag(|i| {
            let at = within[i] - a;
            (share(falls[at]) + left[stretch[at]]).clamp(DRAG[0], DRAG[1])
        });
'''+s[j:]
open(f,'w').write(s)
