# meas.sh <name> <mp4> [ss]: the comparison crop's lower half, 960x272 and 480x136, 75 frames
cd /tmp/foam3
ffmpeg -loglevel error -y -i $2 -ss ${3:-0} -frames:v 75 -vf "scale=1920:1080,crop=1100:620:100:460,scale=960:-2,crop=960:272:0:270,format=gray" -f rawvideo g-$1.raw
ffmpeg -loglevel error -y -i $2 -ss ${3:-0} -frames:v 75 -vf "scale=1920:1080,crop=1100:620:100:460,scale=960:-2,crop=960:272:0:270,scale=480:136,format=gray" -f rawvideo h-$1.raw
