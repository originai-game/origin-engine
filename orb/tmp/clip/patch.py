p='crates/og-env/src/river/shallow.rs';s=open(p).read()
def sub(a,b):
    global s
    assert s.count(a)==1,a[:60]
    s=s.replace(a,b)
sub('''                let depth = (cell.depth + owed).max(0.0);
                let mut momentum''','''                let depth = (cell.depth + owed).max(0.0);
                CLIP.with_borrow_mut(|c| {
                    let a = f64::from(area);
                    let before = f64::from((-(cell.depth + self.owed[i])).max(0.0));
                    let after = f64::from((-(cell.depth + owed)).max(0.0));
                    c.steps += 1;
                    if after > before { c.times += 1; c.clipped += (after - before) * a; c.deepest = c.deepest.max(after - before); }
                    if cell.depth > 1e-3 { c.ratio = c.ratio.max(-(scale * change.depth) / cell.depth); }
                });
                let mut momentum''')
s=s.replace('const DRY: f32 = 1e-6;','''#[derive(Default, Debug)]
pub struct Clip { pub steps: u64, pub times: u64, pub clipped: f64, pub deepest: f64, pub ratio: f32 }
thread_local! { pub static CLIP: std::cell::RefCell<Clip> = Default::default(); }
const DRY: f32 = 1e-6;''',1)
open(p,'w').write(s)
q='crates/og-env/src/river/channel.rs'
open(q,'a').write(open('/tmp/clip/test.rs').read())
