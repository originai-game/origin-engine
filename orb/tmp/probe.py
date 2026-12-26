p='/home/user/workspace/repo/crates/og-env/src/river/shallow.rs'
s=open(p).read()
s=s.replace("            let sub_dt = remaining.min(0.24 / rate);\n","            let sub_dt = remaining.min(0.24 / rate);\n            if std::env::var(\"PROBE\").is_ok() { eprintln!(\"SUB blocks {} moved {} step {} rate {rate:.1}\", self.moved.len(), work.stirred.len(), self.steps); }\n",1)
open(p,'w').write(s)
