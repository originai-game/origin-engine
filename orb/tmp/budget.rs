
    /// Force along the course per stretch of a tenth: what the levels push, what
    /// running water takes, what the bed takes (m4/s2), and the drag's clamps.
    fn budget(r: &River, st: &[Station], label: &str) {
        let c = &r.channels[0];
        let mut still = c.grid.clone();
        for cell in &mut still.cells {
            cell.momentum = Vec2::ZERO;
        }
        let stat = still.pull(9.81);
        let all = c.grid.pull(9.81);
        let mut t = vec![[0.0f64; 6]; 10];
        for i in 0..c.mesh.len() {
            if !c.grid.accepts_impulse(i) {
                continue;
            }
            let p = r.grid_origin + c.mesh.centre(i);
            let Some((at, _)) = r.project(p, c.segments.clone()) else { continue };
            let along = (r.points[at + 1] - r.points[at]).xz().normalize();
            let k = (at * 10 / (st.len() - 1)).min(9);
            let u = c.grid.cells[i].velocity();
            let a = c.mesh.size(i).powi(2);
            let drag = c.grid.drag(i);
            t[k][0] += f64::from(stat[i].dot(along));
            t[k][1] += f64::from((all[i] - stat[i]).dot(along));
            t[k][2] -= f64::from(drag * u.length() * u.dot(along) * a);
            t[k][3] += f64::from(a);
            t[k][4] += f64::from(a * f32::from(u8::from(drag <= DRAG[0])));
            t[k][5] += f64::from(a * f32::from(u8::from(drag >= DRAG[1])));
        }
        eprintln!("  BUDGET {label}");
        for v in &t {
            eprintln!("    push {:8.2} runs {:8.2} bed {:8.2} | per area {:.4} {:.4} {:.4} | least {:.2} most {:.2}", v[0], v[1], v[2], v[0] / v[3], v[1] / v[3], v[2] / v[3], v[4] / v[3], v[5] / v[3]);
        }
    }
