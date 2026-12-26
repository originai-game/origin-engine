import re
s=open('/tmp/fl/v-per.sh').read()
a=s.index('P="const FOAM_FLOW'); b=s.index('\nkeep=$out')
subs='''F="const FOAM_PATCH_FRAY: f32 = 0.3;"; L="const FOAM_PATCH_LACE: f32 = 0.7;"
sub s1 "$F" "const FOAM_PATCH_FRAY: f32 = 0.15;"; nl s1; sub s1 "$L" "const FOAM_PATCH_LACE: f32 = 0.35;"; nl s1; sub s1 "- 0.35 * (1.0 - bubbles)" "- 0.18 * (1.0 - bubbles)"
sub s2 "$F" "const FOAM_PATCH_FRAY: f32 = 0.3;"; nl s2; sub s2 "$L" "const FOAM_PATCH_LACE: f32 = 0.2;"
'''
s=s[:a]+subs+s[b:]
s=s.replace('for v in p4 p6; do','for v in as s1 s2; do').replace('$tools/ffmpeg -loglevel error','cp $out/r/v010.png $keep/$v-1.png; cp $out/r/v025.png $keep/$v-2.png\n  $tools/ffmpeg -loglevel error',1)
s=s.rstrip()+'\nexport SIZE=1920x1080\nfor v in shoal pool ledge stone; do run s-$v "" "0.1:$v;8:screenshot:a.png;8.5:screenshot:b.png;8.6:quit"; done\n'
open('/tmp/fl/v-car.sh','w').write(s)
