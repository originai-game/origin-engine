cd /home/user/workspace/repo; . .agents/environment; cargo test --release -p og-env --lib -- --nocapture scratch_cpu > /tmp/cpu.log 2>&1; echo EXIT $? >> /tmp/cpu.log
