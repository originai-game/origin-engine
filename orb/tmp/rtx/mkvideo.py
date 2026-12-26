# writes runs-v.sh: N seconds at 30 fps of the falls and pool views, encoded on the host
import sys
sec=float(sys.argv[1]) if len(sys.argv)>1 else 3.0
print('''if [ ! -x $tools/ffmpeg ]; then
  curl -fsSL --retry 3 -o /tmp/ff.tgz https://registry.npmjs.org/@ffmpeg-installer/linux-x64/-/linux-x64-4.1.0.tgz &&
  echo "b836abe532912ae6c3388dbe713952af293a3d005fc9e4d34d52f14da99dda71  /tmp/ff.tgz" | sha256sum -c && tar xzf /tmp/ff.tgz -C /tmp package/ffmpeg && install -m755 /tmp/package/ffmpeg $tools/ffmpeg
fi''')
for view in ('pool','falls'):
    c=[f'0.1:{view}']+[f'{1.6+k/30:.4f}:screenshot:v{k:03}.png' for k in range(int(sec*30))]+[f'{1.6+sec+.1:.3f}:quit']
    print(f"run v{view} '' '{';'.join(c)}'")
    print(f'''[ -f "$out/v{view}/v010.png" ] && $tools/ffmpeg -loglevel error -y -framerate 30 -i "$out/v{view}/v%03d.png" -c:v libx264 -crf 17 -preset medium -pix_fmt yuv420p -movflags +faststart "$out/{view}.mp4"; rm -rf "$out/v{view}"''')
