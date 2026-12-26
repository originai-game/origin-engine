import sys
p='/home/user/workspace/repo/crates/og-env/src/river.rs'
s=open(p).read()
a='''            incoming = channel.advance(dt, incoming);
        }
'''
assert a in s
s=s.replace(a,a+'''        if std::env::var_os("WF_FLOW").is_some() {
            use std::sync::atomic::{AtomicU64, Ordering};
            static N: AtomicU64 = AtomicU64::new(0);
            let n = N.fetch_add(1, Ordering::Relaxed);
            let _ = n;
            for (k, c) in self.channels.iter().enumerate() {
                let lip = c.segments.end;
                if let Some(q) = c.discharge {
                    eprintln!("FLOW {} {k} lip {:.0} {:.0} design {:.1} now {:.1} depth {:.2}", n, self.points[lip].x, self.points[lip].z, self.widths[lip]*self.depths[lip]*self.speeds[lip], q, self.depths[lip]);
                }
            }
        }
''',1)
open(p,'w').write(s)
