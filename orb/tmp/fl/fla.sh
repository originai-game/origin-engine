deadline=$(( $(date +%s) + 960 ))
t() { local n=$1 e=$2; shift 2; for v in "$@"; do ( [ -n "$e" ] && export "$e"; run $n-$v "" "0.1:$v;2.6:screenshot:$v.png;2.7:quit" ); done; }
t base '' ledge; t early FL_COMP=early ledge; t hide FL_COMP=earlyhide ledge
t base '' pool; t early FL_COMP=early pool; t hide FL_COMP=earlyhide pool
t base '' falls; t early FL_COMP=early falls; t hide FL_COMP=earlyhide falls
t base2 '' ledge
