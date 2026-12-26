#!/bin/sh
# Turns the result of CI's `lane` job into starmap's results file, a
# trew/results/v1 document on standard output. CI's `results` job runs it
# with the job's result, as GitHub Actions reports it in `needs`:
#
#   sh scripts/compliance-results.sh lane=success
#
# The `lane` job's clippy, tests, skill check and repository check judge the
# rules in `lane_rules`, so each rule takes the job's result.
# `success` is `pass`, `failure` is `fail`, and `cancelled` and `skipped`
# are `not_run` with the code `starmap::lanes::<result>`. KIT-1 and KIT-3
# have no lane check in full, so a review in standards.toml judges them.
# `lane`, which the ruleset of main requires, is also the one case of
# standards.toml's suite `gates`, printed last as `gates/lane`. The script
# refuses an unknown job, an unknown result, and a job that is missing or
# given twice: it exits with 2, says why on standard error and prints
# nothing on standard output. Every string it prints is fixed, so it needs
# no JSON escaping.
set -eu

# The rules that the `lane` job checks, in the order printed. `cargo xtask
# check` checks BASE-21, and clippy, with clippy.toml, checks BASE-5,
# BASE-24, BASE-50 and PROC-1, as their bindings in rust-standards.toml say.
lane_rules="crumbkit/KIT-2 crumbkit/KIT-4 crumbkit/KIT-5 crumbkit/KIT-6
  crumbkit/KIT-7 crumbkit/KIT-8 crumbkit/KIT-9 crumbkit/KIT-DUR-1 crumbkit/KIT-DUR-2
  crumbkit/KIT-PROC-1 crumbkit/KIT-SKILL-1
  crumbkit/KIT-USE-1 crumbkit/KIT-USE-2
  rust-standards/BASE-5 rust-standards/BASE-21 rust-standards/BASE-24
  rust-standards/BASE-50 rust-standards/PROC-1"

refuse() {
  echo "compliance-results: $1" >&2
  exit 2
}

# A result inherited from the environment would stand in for a missing
# argument, so only the arguments set it.
unset result_lane

for argument in "$@"; do
  job="${argument%%=*}"
  result="${argument#*=}"
  case "$job" in
    lane) ;;
    *) refuse "the job '$job' judges no rule or case; the one job is lane" ;;
  esac
  if [ -n "${result_lane+set}" ]; then
    refuse "the job '$job' is given twice"
  fi
  case "$result" in
    success | failure | cancelled | skipped) ;;
    *) refuse "the job '$job' has the result '$result'; a result is success, failure, cancelled or skipped" ;;
  esac
  result_lane="$result"
done

if [ -z "${result_lane+set}" ]; then
  refuse "the job 'lane' has no result; give lane=<result>"
fi

# The id of each rule and case that takes the job's result, in the order
# printed.
ids=""
for rule in $lane_rules; do
  ids="$ids $rule"
done
ids="$ids gates/lane"

entries=""
for id in $ids; do
  case "$result_lane" in
    success) entry="{\"id\": \"$id\", \"result\": \"pass\"}" ;;
    failure) entry="{\"id\": \"$id\", \"result\": \"fail\", \"output\": \"the lane job failed; its log in this workflow run says why\"}" ;;
    *) entry="{\"id\": \"$id\", \"result\": \"not_run\", \"code\": \"starmap::lanes::$result_lane\", \"message\": \"The lane job was $result_lane, so this run did not judge it.\"}" ;;
  esac
  entries="$entries${entries:+,
}    $entry"
done

printf '{\n  "schema": "trew/results/v1",\n  "rules": [\n%s\n  ]\n}\n' "$entries"
