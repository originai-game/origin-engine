p='/home/user/workspace/repo/crates/og-env/src/river/shallow.rs'
s=open(p).read()
s=s.replace("            let sub_dt = remaining.min(0.24 / rate);\n","""            let sub_dt = remaining.min(0.24 / rate);
            if self.steps == 3000 && self.moved.len() > 10 {
                let mut v: Vec<(f32, usize)> = (0..self.cells.len()).map(|i| { let c = self.cells[i]; (0.25 * (c.velocity().abs().max_element() + (g * c.depth).sqrt()) * self.narrow[i], i) }).collect();
                v.sort_by(|a, b| b.0.total_cmp(&a.0));
                eprintln!("RATES {:?}", v.iter().step_by(4).take(12).map(|x| x.0 as i32).collect::<Vec<_>>());
                for &(r, i) in &v[..3] {
                    eprintln!("WORST {r:.1} {i} {:?} u {:?} area {:.4} drag {} bank {:?} between {:?}", self.cells[i], self.cells[i].velocity(), self.beds[i].area, self.beds[i].drag, self.banks[i], self.between[i]);
                    for f in self.faces.iter().filter(|f| f.low as usize == i || f.high as usize == i) { let j = if f.low as usize == i { f.high } else { f.low } as usize; eprintln!("   {} len {:.3} sill {:?} other {j} {:?} {:?} u {:?}", if f.along_y {"y"} else {"x"}, f.length, f.bed, self.kinds[j], self.cells[j], self.cells[j].velocity()); }
                }
            }
""",1)
open(p,'w').write(s)
