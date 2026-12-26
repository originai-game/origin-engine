cd $1; shift; grep SUB base.txt | head -1
for f in "$@"; do echo "## $f $(grep -h ^SUB $f.txt | head -1)"; awk '/^S /{e[$2]=$6;h[$2]=$10; if($8>1.2&&!hit){hit=$2" "$8" "$11$12$13}} /^D /{m[$2]=$6;q[$2]=$8;w[$2]=$14;o[$2]=$16;at[$2]=$10$11$12}END{for(t=20;t<=300;t+=20)printf "%d:e%s hi%s max%s p99 %s wall%s >1.3:%s%s\n",t,e[t],h[t],m[t],q[t],w[t],o[t],at[t]; print "first>1.2:",hit}' $f.txt; done
