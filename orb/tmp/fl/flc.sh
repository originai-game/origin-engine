deadline=$(( $(date +%s) + 960 ))
t() { local n=$1 e=$2; shift 2; for v in "$@"; do ( [ -n "$e" ] && export "$e"; run $n-$v "" "0.1:$v;2.6:screenshot:$v.png;2.7:quit" ); done; }
t base '' brink; t hide FL_COMP=earlyhide brink; t share FL_BLUR=share brink
SIZE=3840x2160 run base4k '' '0.1:falls;2.7:quit'; ( export FL_COMP=earlyhide; SIZE=3840x2160 run hide4k '' '0.1:falls;2.7:quit' )
