cd /home/user/workspace/repo; . .agents/environment
cargo test -q -j 16 -p og-render --test tests -- every_fragment_entry_has every_module_keeps 2>&1 | grep -E 'fluid 3d|visual fluid|discards|test result|FAILED'
