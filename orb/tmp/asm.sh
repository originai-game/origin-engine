cd /home/user/workspace/repo; . .agents/environment
rm -f target/release/build/og-env/*/out/*.s
cargo rustc --release -p og-env --lib -- --emit asm -C codegen-units=1 > /tmp/asm.log 2>&1; grep -E "^error" -A6 /tmp/asm.log
F=$(ls -t target/release/build/og-env/*/out/*.s | head -1)
awk -v f="$1" '$0 ~ f".*:$"{on=1} on{print} on&&/cfi_endproc/{exit}' "$F" > /tmp/fn.s; wc -l < /tmp/fn.s; awk '{print $1}' /tmp/fn.s | sort | uniq -c | sort -rn | head -${2:-14}
