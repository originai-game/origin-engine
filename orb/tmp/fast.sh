cd /home/user/workspace/repo; . .agents/environment
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=3 CARGO_PROFILE_RELEASE_INCREMENTAL=true
rm -f /tmp/sh.log; "$@" > /tmp/sh.log 2>&1; echo EXIT $? >> /tmp/sh.log
