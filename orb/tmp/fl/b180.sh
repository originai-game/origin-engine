while [ ! -e /tmp/fl/donec ]; do sleep 3; done
exec > /tmp/fl/b180.log 2>&1; rm -f /tmp/fl/done180
cd /home/user/workspace/repo; . .agents/environment
eval "$(sed -n '/^B()/p;/^ST()/p' /tmp/fl/b175.sh)"
B water-screen-light; ST /tmp/fl/lab-m m-new /tmp/fl/v-m.sh; ST /tmp/fl/lab-s d-base /tmp/fl/v-d.sh
echo d > /tmp/fl/done180a
while [ ! -e /tmp/fl/chromedone ]; do sleep 3; done
B water-shoal-table; ST /tmp/fl/lab-s d-tab /tmp/fl/v-d.sh
B 6258369463; ST /tmp/fl/lab-m m-old /tmp/fl/v-m.sh
echo d > /tmp/fl/done180
