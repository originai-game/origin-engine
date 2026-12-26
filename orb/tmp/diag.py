p='/home/user/workspace/repo/crates/og-env/src/river.rs'; s=open(p).read()
a="        let beside = self.beside.as_ref()?;\n"; assert a in s
s=s.replace(a,'        if std::env::var_os("OG_DIAG_NOBESIDE").is_some() { return None; }\n'+a,1)
a="            incoming = channel.advance(dt, incoming);\n        }\n"; assert a in s
s=s.replace(a,a+'''        if std::env::var_os("WF_FLOW").is_some() {
            use std::sync::atomic::{AtomicU64, Ordering};
            static N: AtomicU64 = AtomicU64::new(0);
            let n = N.fetch_add(1, Ordering::Relaxed);
            if n / 5 % 60 == 0 {
                for (k, c) in self.channels.iter().enumerate() {
                    let lip = c.segments.end;
                    eprintln!("FLOW {n} {k} lip {:.0} {:.0} flow {:.2} now {:.2} gain 0 volume 0 start 0", self.points[lip].x, self.points[lip].z, self.flows[lip].unwrap_or(-1.), c.discharge.unwrap_or(-1.));
                }
            }
        }
''',1)
open(p,'w').write(s)
