deadline=$(( $(date +%s) + 2400 ))
t() { local n=$1; shift; for v in falls pool ledge brink; do ( export "$@" FL_X=1; run $n-$v '' "0.1:$v;2.6:screenshot:$v.png;2.7:quit" ); done; }
t base FL_COMP=
t share FL_BLUR=share
t blur0 FL_BLUR=none
t nofind FL_BLUR=nofind
t nodraw FL_DRAWS=none
t surface FL_DRAWS=surface
t sun1 FL_COMP=sun1
t mid1 FL_COMP=mid1
t thick0 FL_COMP=thick0
t packets0 FL_COMP=packets0
t base2 FL_COMP=
SIZE=3840x2160 run base4k-falls '' "0.1:falls;2.7:quit"
( export FL_BLUR=share; SIZE=3840x2160 run share4k-falls '' "0.1:falls;2.7:quit" )
