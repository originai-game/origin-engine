exec > /tmp/fl/b202.log 2>&1; rm -f /tmp/fl/done202
cd /home/user/workspace/repo; . .agents/environment
eval "$(grep -E '^(B|ST)\(\)' /tmp/fl/b175.sh)"
cp /tmp/fl/og-w /tmp/fl/og-base; cp /tmp/fl/w.node /tmp/fl/base.node
B water-hull-press
echo d > /tmp/fl/done202
