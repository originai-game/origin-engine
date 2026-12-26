sec(){ awk -v s="T $2 s" 'index($0,"T ")==1{on=index($0,s)==1} on&&/^R/' /tmp/dump-$1.log; }
for t in $@; do echo "--- t=$t   NEW | MAIN"; paste <(sec new $t) <(sec main $t | cut -c7-); done
