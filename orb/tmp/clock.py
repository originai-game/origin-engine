p='/home/user/workspace/repo/crates/og-env/src/river/shallow.rs'
s=open(p).read()
s=s.replace("const DRY: f32 = 1e-6;","""const DRY: f32 = 1e-6;
pub static CLOCK: [std::sync::atomic::AtomicU64; 8] = [const { std::sync::atomic::AtomicU64::new(0) }; 8];
fn tick(k: usize, t: &mut std::time::Instant) { CLOCK[k].fetch_add(t.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed); *t = std::time::Instant::now(); }""",1)
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r("            work.stirred.clear();\n","            let mut t = std::time::Instant::now();\n            work.stirred.clear();\n")
r("            let sub_dt = remaining.min(0.24 / rate);\n","            tick(0, &mut t);\n            let sub_dt = remaining.min(0.24 / rate);\n")
r("                self.pass(g, &awake, &reach, &mut work);\n","                tick(1, &mut t);\n                self.pass(g, &awake, &reach, &mut work);\n                t = std::time::Instant::now();\n")
r("            work.awake = awake;\n","            work.awake = awake;\n            tick(2, &mut t);\n")
r("        let count = self.cells.len();\n        work.velocity","        let mut t = std::time::Instant::now();\n        let count = self.cells.len();\n        work.velocity")
r("        self.steepen(reach, work);\n","        tick(3, &mut t);\n        self.steepen(reach, work);\n        tick(4, &mut t);\n")
r("        let changes = &mut work.changes;\n        for i in awake.iter()","        tick(5, &mut t);\n        let changes = &mut work.changes;\n        for i in awake.iter()")
r("        for &(i, pour) in &self.pours {","        tick(6, &mut t);\n        for &(i, pour) in &self.pours {")
open(p,'w').write(s)
p='/home/user/workspace/repo/crates/og-env/src/river.rs'
s=open(p).read()
s+='\npub fn clocks() -> Vec<u64> { shallow::CLOCK.iter().map(|c| c.load(std::sync::atomic::Ordering::Relaxed)).collect() }\n'
open(p,'w').write(s)
p='/home/user/workspace/repo/crates/og-env/examples/scratch_dump.rs'
s=open(p).read()
s=s.replace("        spent += t","        eprintln!(\"CLOCK rate/near/settle/clear/steepen/faces/banks {:?} us\", og_env::river::clocks().iter().map(|c| c / 1000 / u64::from(ticks.max(1) as u32)).collect::<Vec<_>>());\n        spent += t",1)
open(p,'w').write(s)
