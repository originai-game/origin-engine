# steepen: one loop over the faces, one over the cells
r('''    changing: Vec<[([f32; 4], [f32; 2]); 2]>,
''','''    changing: Vec<[([f32; 4], [f32; 2]); 2]>,
''')
a=s.index("        for (first, faces) in self\n", s.index("    fn steepen("))
b=s.index("        slopes.clear();",a)
s=s[:a]+'''        for ((face, way), [to_low, to_high]) in
            self.faces.iter().zip(&*self.ways).zip(&*self.reaches)
        {
            let (i, j) = (face.low as usize, face.high as usize);
            // Between the middles.
            let run = to_low - to_high;
            if *way != Way::Open
                || run <= 0.0
                || self.cells[i].depth <= DRY
                || self.cells[j].depth <= DRY
            {
                continue;
            }
            let change = (velocity[j] - velocity[i]) / run * face.length;
            let axis = usize::from(face.along_y);
            let (sum, open) = &mut changing[i][axis];
            sum[2] += change.x;
            sum[3] += change.y;
            open[1] += face.length;
            let (sum, open) = &mut changing[j][axis];
            sum[0] += change.x;
            sum[1] += change.y;
            open[0] += face.length;
        }
'''+s[b:]
r('''    if a * b <= 0.0 {
        0.0
    } else if a.abs() < b.abs() {
        a
    } else {
        b
    }
''','''    // Chosen, not branched to: which it is changes from cell to cell.
    let least = if a.abs() < b.abs() { a } else { b };
    if a * b <= 0.0 { 0.0 } else { least }
''')
