#!/usr/bin/env bash
# Five runs of the sampled transfer comparison (#72), alternating which path
# leads each timed pair: runs 1, 3 and 5 time the pipeline first, runs 2 and
# 4 the copy loop first. Records the exact commit and the host environment,
# and writes every raw sample and a per-run summary under RESULTS_DIR.
#
# Run it on a quiet machine: nothing else compiling, on mains power. It
# refuses a dirty working tree, because the commit must name the code timed.
#
# Usage: scripts/transfer_pipeline_samples.sh RESULTS_DIR [SAMPLES] [WARMUP]
#   SAMPLES  timed pairs per comparison and run (default 500)
#   WARMUP   untimed pairs per comparison and run (default 20)
#
# Layout of RESULTS_DIR (created; must not exist):
#   environment.txt       commit, machine, CPU, OS, toolchain, power, load
#   summary-all.tsv       every run's summary, with a leading run column
#   run-N/samples.tsv     every timed sample of run N
#   run-N/summary.tsv     p50, p90, p99 and maximum per workload and clock
#   run-N/process-time.txt  /usr/bin/time for the whole run process
#   run-N/load-before.txt, run-N/load-after.txt  uptime around the run
set -euo pipefail

readonly usage="usage: transfer_pipeline_samples.sh RESULTS_DIR [SAMPLES] [WARMUP]"
readonly results="${1:?$usage}"
readonly samples="${2:-500}"
readonly warmup="${3:-20}"
readonly runs=5
repository="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
readonly repository
readonly binary_name=keep-transfer-pipeline-samples

case "$(uname -s)" in
  Darwin) time_flag=-l ;;
  Linux) time_flag=-v ;;
  *) printf 'unsupported host: %s\n' "$(uname -s)" >&2; exit 2 ;;
esac
readonly time_flag

cd -- "$repository"
if [[ -n "$(git status --porcelain --untracked-files=normal)" ]]; then
  printf 'refusing: the working tree is dirty; commit first\n' >&2
  exit 1
fi
commit="$(git rev-parse HEAD)"
readonly commit

# Run the executable Cargo reports building, not a guessed target/ path:
# CARGO_TARGET_DIR, build.target-dir and other configuration can move it, and
# a stale binary left in the default place would be timed under this commit.
binary="$(
  cargo build --release --locked -p keep-benchmark --bin "$binary_name" \
    --message-format=json-render-diagnostics \
    | grep -F '"reason":"compiler-artifact"' \
    | grep -F "\"name\":\"$binary_name\"" \
    | sed -n 's/.*"executable":"\([^"]*\)".*/\1/p'
)" || binary=
readonly binary
if [[ -z "$binary" || "$binary" == *$'\n'* || "$binary" == *\\* || ! -x "$binary" ]]; then
  printf 'refusing: Cargo did not report exactly one usable %s executable\n' "$binary_name" >&2
  exit 1
fi

mkdir -- "$results"

section() {
  local title="$1"
  shift
  printf '## %s\n' "$title"
  "$@" 2>&1 || printf '(unavailable)\n'
  printf '\n'
}

darwin_environment() {
  section 'machine model' sysctl -n hw.model
  section 'CPU' sysctl -n machdep.cpu.brand_string
  section 'cores (logical, physical, performance, efficiency)' \
    sysctl -n hw.logicalcpu hw.physicalcpu hw.perflevel0.physicalcpu hw.perflevel1.physicalcpu
  section 'memory bytes' sysctl -n hw.memsize
  section 'OS version' sw_vers
  section 'power source and battery' pmset -g batt
  section 'power settings' pmset -g
  section 'thermal state' pmset -g therm
}

linux_environment() {
  section 'machine model' cat /sys/devices/virtual/dmi/id/product_name
  section 'CPU' lscpu
  section 'memory' grep MemTotal /proc/meminfo
  section 'OS version' cat /etc/os-release
  section 'power supply' sh -c 'cat /sys/class/power_supply/*/uevent'
  section 'CPU frequency governor' sh -c 'cat /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor | sort | uniq -c'
}

{
  printf '# Sampled transfer comparison (#72)\n\n'
  section 'commit' printf '%s\n' "$commit"
  section 'started (UTC)' date -u +%Y-%m-%dT%H:%M:%SZ
  section 'settings' printf 'runs=%s samples=%s warmup=%s\n' "$runs" "$samples" "$warmup"
  # Not `uname -a`: the host name can carry a network domain.
  section 'kernel' uname -srvm
  if [[ "$time_flag" == -l ]]; then darwin_environment; else linux_environment; fi
  section 'rustc' rustc -vV
  section 'cargo' cargo -V
  section 'load average' uptime
  section 'busiest processes (%CPU, command)' sh -c 'ps -A -o pcpu=,comm= | sort -rn | head -n 15'
} >"$results/environment.txt"

for run in $(seq 1 "$runs"); do
  if (( run % 2 == 1 )); then order=pipeline-first; else order=copy-loop-first; fi
  run_dir="$results/run-$run"
  mkdir -- "$run_dir"
  uptime >"$run_dir/load-before.txt"
  /usr/bin/time "$time_flag" "$binary" "$order" "$samples" "$warmup" "$run_dir" \
    2>"$run_dir/process-time.txt"
  uptime >"$run_dir/load-after.txt"
done

{
  printf 'run\t'
  head -n 1 "$results/run-1/summary.tsv"
  for run in $(seq 1 "$runs"); do
    tail -n +2 "$results/run-$run/summary.tsv" | while IFS= read -r line; do
      printf '%s\t%s\n' "$run" "$line"
    done
  done
} >"$results/summary-all.tsv"

{
  section 'finished (UTC)' date -u +%Y-%m-%dT%H:%M:%SZ
  section 'load average at finish' uptime
} >>"$results/environment.txt"

printf 'wrote %s\n' "$results"
