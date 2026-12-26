    /// Water through the faces between cells `side` puts apart, low to high (m3/s).
    #[cfg(test)]
    pub fn through(&self, g: f32, side: impl Fn(usize) -> Option<bool>) -> f32 {
        let mut work = Work {
            velocity: self.cells.iter().map(|c| c.velocity()).collect(),
            ..Work::default()
        };
        self.steepen(&mut work);
        let runs = |i: usize| matches!(self.kinds.get(i), Some(Kind::Fluid | Kind::Reservoir));
        let mut q = 0.0;
        for face in &*self.faces {
            let (i, j) = (face.low as usize, face.high as usize);
            if !runs(i) || !runs(j) {
                continue;
            }
            let (Some(a), Some(b)) = (side(i), side(j)) else { continue };
            if a == b {
                continue;
            }
            let n = if face.along_y { Vec2::Y } else { Vec2::X };
            let axis = usize::from(face.along_y);
            let edge = |i: usize| {
                { (self.cells[i], work.velocity[i] + work.slopes[i][axis][0] * self.reach(i, face)) }
            };
            let (flux, _) = across(edge(i), edge(j), face.bed, n, g);
            q += face.length * flux.depth * if b { 1.0 } else { -1.0 };
        }
        q
    }

