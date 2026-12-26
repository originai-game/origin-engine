deadline=$(( $(date +%s) + 1100 )); export SIZE=960x540
if [ ! -x $tools/ffmpeg ]; then
  curl -fsSL --retry 3 -o /tmp/ff.tgz https://registry.npmjs.org/@ffmpeg-installer/linux-x64/-/linux-x64-4.1.0.tgz &&
  echo "b836abe532912ae6c3388dbe713952af293a3d005fc9e4d34d52f14da99dda71  /tmp/ff.tgz" | sha256sum -c && tar xzf /tmp/ff.tgz -C /tmp package/ffmpeg && install -m755 /tmp/package/ffmpeg $tools/ffmpeg
fi
sub(){ printf '%s\n=>\n%s\n' "$2" "$3" >> /tmp/$1; }
nl(){ printf '\n====\n' >> /tmp/$1; }
sub field "let patched = smoothstep(FOAM_PATCH_EDGE - 0.1, FOAM_PATCH_EDGE + 0.1, inside) * mix(1.0, bubbles, 0.35 * (1.0 - fresh));" "let patched = smoothstep(FOAM_PATCH_EDGE - 0.1, FOAM_PATCH_EDGE + 0.1, s.cover);"; nl field
sub field "  let opacity = 1.0 - (1.0 - mass) * (1.0 - web);" "  web = 0.0; let opacity = 1.0 - (1.0 - mass) * (1.0 - web);"
sub noweb "  let opacity = 1.0 - (1.0 - mass) * (1.0 - web);" "  web = 0.0; let opacity = 1.0 - (1.0 - mass) * (1.0 - web);"
sub hold "let life = f32(k % FOAM_PATCH_STEPS) / f32(FOAM_PATCH_STEPS);" "let life = 0.5;"
sub nofoam "let a = f.opacity *" "let a = 0.0 * f.opacity *"

keep=$out
C="0.1:shoal;6.0000:screenshot:v000.png;6.0333:screenshot:v001.png;6.0667:screenshot:v002.png;6.1000:screenshot:v003.png;6.1333:screenshot:v004.png;6.1667:screenshot:v005.png;6.2000:screenshot:v006.png;6.2333:screenshot:v007.png;6.2667:screenshot:v008.png;6.3000:screenshot:v009.png;6.3333:screenshot:v010.png;6.3667:screenshot:v011.png;6.4000:screenshot:v012.png;6.4333:screenshot:v013.png;6.4667:screenshot:v014.png;6.5000:screenshot:v015.png;6.5333:screenshot:v016.png;6.5667:screenshot:v017.png;6.6000:screenshot:v018.png;6.6333:screenshot:v019.png;6.6667:screenshot:v020.png;6.7000:screenshot:v021.png;6.7333:screenshot:v022.png;6.7667:screenshot:v023.png;6.8000:screenshot:v024.png;6.8333:screenshot:v025.png;6.8667:screenshot:v026.png;6.9000:screenshot:v027.png;6.9333:screenshot:v028.png;6.9667:screenshot:v029.png;7.0000:screenshot:v030.png;7.0333:screenshot:v031.png;7.0667:screenshot:v032.png;7.1000:screenshot:v033.png;7.1333:screenshot:v034.png;7.1667:screenshot:v035.png;7.2000:screenshot:v036.png;7.2333:screenshot:v037.png;7.2667:screenshot:v038.png;7.3000:screenshot:v039.png;7.3333:screenshot:v040.png;7.3667:screenshot:v041.png;7.4000:screenshot:v042.png;7.4333:screenshot:v043.png;7.4667:screenshot:v044.png;7.5000:screenshot:v045.png;7.5333:screenshot:v046.png;7.5667:screenshot:v047.png;7.6000:screenshot:v048.png;7.6333:screenshot:v049.png;7.6667:screenshot:v050.png;7.7000:screenshot:v051.png;7.7333:screenshot:v052.png;7.7667:screenshot:v053.png;7.8000:screenshot:v054.png;7.8333:screenshot:v055.png;7.8667:screenshot:v056.png;7.9000:screenshot:v057.png;7.9333:screenshot:v058.png;7.9667:screenshot:v059.png;8.0000:screenshot:v060.png;8.0333:screenshot:v061.png;8.0667:screenshot:v062.png;8.1000:screenshot:v063.png;8.1333:screenshot:v064.png;8.1667:screenshot:v065.png;8.2000:screenshot:v066.png;8.2333:screenshot:v067.png;8.2667:screenshot:v068.png;8.3000:screenshot:v069.png;8.3333:screenshot:v070.png;8.3667:screenshot:v071.png;8.4000:screenshot:v072.png;8.4333:screenshot:v073.png;8.4667:screenshot:v074.png;8.6:quit"
for v in as field noweb nofoam; do
  out=/tmp/vf; rm -rf $out; mkdir -p $out
  if [ $v = as ]; then run r '' "$C"; else OG_SUB=/tmp/$v run r '' "$C"; fi
  grep -c "OG_SUB hit" $out/r.err; cat $out/codes.txt
  $tools/ffmpeg -loglevel error -y -framerate 30 -i "$out/r/v%03d.png" -c:v libx264 -crf 12 -pix_fmt yuv420p "$keep/$v.mp4"
done
out=$keep
