deadline=$(( $(date +%s) + 960 ))
t() { local n=$1 e=$2; shift 2; for v in "$@"; do ( [ -n "$e" ] && export "$e"; run $n-$v "" "0.1:$v;2.6:screenshot:$v.png;2.7:quit" ); done; }
t base3 '' ledge; t share FL_BLUR=share ledge falls; t blur0 FL_BLUR=none ledge; t packets0 FL_COMP=packets0 ledge pool; t nodraw FL_DRAWS=none ledge; t surface FL_DRAWS=surface ledge; t sun1 FL_COMP=sun1 ledge; t mid1 FL_COMP=mid1 ledge; t thick0 FL_COMP=thick0 ledge
