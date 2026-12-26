while [ ! -f /tmp/fl/done118 ]; do sleep 1; done; exec > /tmp/fl/b122.log 2>&1; rm -f /tmp/fl/done122; cd /home/user/workspace/repo
p(){ NOCHECK=--no-check LAB=$1 bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-diag /tmp/fl/diag.node $3 | grep -E "tar.gz|build id" | cut -c1-200; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; }
p /tmp/fl/lab-t film-t /tmp/fl/v-film.sh; p /tmp/fl/lab-k film-k /tmp/fl/v-film-k.sh; p /tmp/fl/lab-s film-s /tmp/fl/v-film-s.sh; p /tmp/fl/lab-a film-a2 /tmp/fl/v-film-a.sh; p /tmp/fl/lab-t m-t-4 /tmp/fl/v-ms-t.sh
echo d > /tmp/fl/done122
