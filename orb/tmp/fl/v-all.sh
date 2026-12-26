ms(){ run "$1" '' "$2" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$1.ms"; rm -f "$out/t.trace"; }
use(){ cd "$1"; at=$PWD/labs/world; export OG_PRELOADED_PROJECT_JSON="$(sed "s#@ROOT@#$at#g" $at/project.json)" OG_PRELOADED_STRINGS_JSON="$(sed "s#@ROOT@#$at#g" $at/strings.json)"; }
top=$PWD
if [ -z "$MSONLY" ]; then
SIZE=1280x720 run boat '' "0.1:boat;0.1:swell;5:record:start:boat.mp4:1280x720:30;11:record:stop;11.1:quit"
for v in across down; do SIZE=1280x720 run gale-$v '' "0.1:gale;0.1:swell;0.1:$v;5:record:start:$v.mp4:1280x720:30;9:record:stop;9.1:quit"; done
run still '' "0.1:gale;0.1:swell;0.1:across;6:screenshot:g0.png;8:screenshot:g1.png;8.1:quit"
run day '' "0.1:boat;0.1:swell;8:screenshot:d0.png;9.5:screenshot:d1.png;9.6:quit"; jpg
use $top/w2
run inland '' "0.1:rocks;8:screenshot:rocks.png;8.1:below;14:screenshot:below.png;14.1:pool;19:screenshot:pool.png;19.2:quit"; jpg
fi
use $top/w3; [ -d /tmp/hbparts ] && cat /tmp/hbparts/part.* | tar xz -C labs/world
[ -z "$MSONLY" ] && SIZE=1280x720 run harbour '' '0.05:show:playing;0.3:key_down:KeyW;36:record:start:harbour.mp4:1280x720:30;42:record:stop;42.1:quit'
for r in 0 1; do ms harbour-$r '0.05:show:playing;0.3:key_down:KeyW;12:quit'; done
use $top
for r in 0 1; do ms day-$r "0.1:boat;0.1:swell;8:quit"; ms gale-$r "0.1:gale;0.1:swell;0.1:across;8:quit"; done
use $top/w2
for r in 0 1; do for v in rocks below; do ms $v-$r "0.1:$v;8:quit"; done; done
