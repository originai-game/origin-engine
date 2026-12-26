cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/each.log 2>&1
bash /tmp/w8.sh; echo W8DONE
for c in $(git rev-list --reverse origin/main..water-lip-bed); do git checkout -q $c; echo "== $(git log --oneline -1)"; cargo clippy --workspace --all-targets -- -D warnings 2>&1 | grep -E "^error|^warning: unused|Finished" -A6 | head -20; done
git checkout -q water-lip-bed; echo EACHDONE
