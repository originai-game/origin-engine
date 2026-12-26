# pair.sh NAME: NAMEf.tar.gz (full.sh) plus main's build as addon-old
set -e; n=$1; D=/tmp/rtx/${n}p; rm -rf $D; mkdir $D; tar xzf /tmp/rtx/${n}f.tar.gz -C $D
mv $D/addon.node $D/addon-new.node; mv $D/build-id $D/build-id-new
tar xzf /tmp/rtx/m1.tar.gz -C $D ./addon.node ./build-id; mv $D/addon.node $D/addon-old.node; mv $D/build-id $D/build-id-old
cp $D/addon-new.node $D/addon.node; cp $D/build-id-new $D/build-id
rm $D/addon.node; cp /tmp/runs-r.sh $D/runs.sh
tar czf $D.tar.gz -C $D .; head -c 20 $D/build-id-new; echo; head -c 20 $D/build-id-old; echo; ls $D $D/engine/src/node; rm -rf $D; ls -la $D.tar.gz
