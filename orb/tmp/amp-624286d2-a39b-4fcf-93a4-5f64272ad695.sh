set -eu
if [ ! -d /home/user/workspace/repo/.git ]; then
  exit 1
fi
if git -C /home/user/workspace/repo rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  exit 0
fi
exit 1