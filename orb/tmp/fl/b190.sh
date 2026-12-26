exec > /tmp/fl/b190.log 2>&1; rm -f /tmp/fl/done190
cd /home/user/workspace/repo; . .agents/environment
eval "$(sed -n '/^B()/p;/^ST()/p' /tmp/fl/b175.sh)"
B water-effect-stir
echo d > /tmp/fl/done190
