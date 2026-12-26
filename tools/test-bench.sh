#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p .work/tmp
scratch=$(mktemp -d "$PWD/.work/tmp/bench-test.XXXXXX")
trap 'rm -rf "$scratch"' EXIT HUP INT TERM
sh tools/bench.sh --dry-run --tier edit > "$scratch/out"
grep -q '^driver: sh tools/test-bench.sh$' "$scratch/out"
grep -q '^excluded: storm: above tier edit$' "$scratch/out"
sh tools/bench.sh --dry-run --tier change --area engine --skip storm > "$scratch/out"
grep -q '^handle: cargo bench' "$scratch/out"
if grep -q '^storm: cargo bench' "$scratch/out"; then exit 1; fi
for args in '--workload nonsense' '--area nonsense' '--tier edit --workload storm' '--tier change --workload engine'; do
  if sh tools/bench.sh --dry-run $args > "$scratch/out" 2>&1; then echo "unexpected selection: $args" >&2; exit 1; fi
done
before=$(if [ -d .work/bench ]; then ls -a .work/bench; fi)
sh tools/bench.sh --dry-run --tier edit > "$scratch/out"
after=$(if [ -d .work/bench ]; then ls -a .work/bench; fi)
[ "$before" = "$after" ]
mkdir -p "$scratch/bin"
for tool in sh dirname cut grep uname; do ln -s "$(command -v "$tool")" "$scratch/bin/$tool"; done
if PATH="$scratch/bin" sh tools/bench.sh --tier change --workload parse > "$scratch/out" 2>&1; then echo 'missing cargo accepted' >&2; exit 1; fi
grep -q 'missing cargo' "$scratch/out"
[ "$after" = "$(if [ -d .work/bench ]; then ls -a .work/bench; fi)" ]
printf '%s\n' 'bench selection, dry run and preflight tests passed'

# Exercise the actual combined driver with stubbed benchmark producers. Timing
# and daemon probes are placeholders; only status propagation is under test.
mkdir -p "$scratch/measure/tools" "$scratch/measure/target/release" "$scratch/measure-bin"
cp tools/measure-perf.sh "$scratch/measure/tools/"
cat > "$scratch/measure/target/release/mdevd-coldplug" <<'EOF_COLDPLUG'
#!/bin/sh
exit 0
EOF_COLDPLUG
chmod +x "$scratch/measure/target/release/mdevd-coldplug"
cat > "$scratch/measure-bin/cargo" <<'EOF_CARGO'
#!/bin/sh
set -eu
case "$1" in
    build) exit 0 ;;
    bench)
        [ "$2" = --locked ] && [ "$3" = --bench ]
        printf '%s\n' "$4" >> "$MEASURE_TRACE"
        if [ "$4" = "$MEASURE_FAIL" ]; then
            echo "bench $4 injected failure" >&2
            for i in 1 2 3 4 5 6 7 8 9 10; do echo "bench output $i"; done
            exit 17
        fi
        echo "bench $4 completed"
        ;;
    *) exit 99 ;;
esac
EOF_CARGO
cat > "$scratch/measure-bin/python3" <<'EOF_PYTHON'
#!/bin/sh
set -eu
case "$1" in
    -c) echo 100 ;;
    */idle_probe.py) printf 'idle\n' >> "$MEASURE_TRACE"; echo 0 ;;
    *) exit 98 ;;
esac
EOF_PYTHON
chmod +x "$scratch/measure-bin/"*
for failed in storm parse handle none; do
    trace=$scratch/measure-$failed.trace
    : > "$trace"
    status=0
    MEASURE_TRACE="$trace" MEASURE_FAIL="$failed" PATH="$scratch/measure-bin:$PATH" \
        sh "$scratch/measure/tools/measure-perf.sh" > "$scratch/measure.out" 2>&1 || status=$?
    case $failed in
        storm) expected='storm' ;;
        parse) expected='storm parse' ;;
        handle) expected='storm parse handle' ;;
        none) expected='storm parse handle idle' ;;
    esac
    if [ "$failed" = none ]; then
        [ "$status" = 0 ]
        grep -q 'measure-perf: OK' "$scratch/measure.out"
    else
        if [ "$status" != 17 ]; then echo "measure-perf hid $failed status: $status" >&2; exit 1; fi
        grep -q "bench $failed injected failure" "$scratch/measure.out"
        if grep -q 'measure-perf: OK' "$scratch/measure.out"; then exit 1; fi
    fi
    [ "$(tr '\n' ' ' < "$trace")" = "$expected " ]
done
printf '%s\n' 'combined benchmark failure propagation tests passed'
