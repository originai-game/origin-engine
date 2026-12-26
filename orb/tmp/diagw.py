import subprocess,sys
exec(open('/tmp/diagv.py').read())
s=open(p).read()
a='    format!("{COLLIDERS}\\n{w}")'; assert a in s
s=s.replace(a,'''    if on.contains("perm") {
        for f in ["p2g_1", "p2g_2"] {
            let at = w.find(&format!("fn {f}(")).unwrap();
            let end = at + w[at..].find("\\n}\\n").unwrap();
            let body = w[at..end].replacen("    let p = particles[id.x];", "    let idx = (id.x * 61u) % head[N];\\n    let p = particles[idx];", 1).replace("particles[id.x].v.w", "particles[idx].v.w");
            assert!(body.contains("idx"));
            w = format!("{}{}{}", &w[..at], body, &w[end..]);
        }
    }
    format!("{COLLIDERS}\\n{w}")''')
open(p,'w').write(s)
subprocess.run([sys.executable,'-I','/tmp/water-diag/apply_dump.py','/home/user/workspace/repo'],check=True)
