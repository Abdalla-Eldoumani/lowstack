#!/bin/bash
# Each program must give the same result from the prototype compiler as from gcc or rustc.
cd "$(dirname "$0")"
pass=0; total=0
for f in c/t*.c; do
  gcc -O0 -w -o /tmp/tc "$f" && /tmp/tc; want=$?
  got=$(node run.js "$f" c | sed -E 's/^exit (-?[0-9]+).*/\1/'); got8=$(( (got % 256 + 256) % 256 )) 2>/dev/null || got8="$got"
  total=$((total+1)); if [ "$want" = "$got8" ]; then pass=$((pass+1)); else echo "MISMATCH $f: gcc=$want ours=$got"; fi
done
for f in rs/r*.rs; do
  sed -E 's/^fn main\(\) \{ let (r|total) = (run|fill)\(\); \}/fn main() { std::process::exit(\2() as i32); }/' "$f" > /tmp/tr.rs
  rustc -A warnings -o /tmp/tr /tmp/tr.rs 2>/tmp/rerr; rc=$?
  if [ $rc -ne 0 ]; then want="rustc-error: $(grep -m1 '^error' /tmp/rerr)"; else out=$(/tmp/tr 2>&1); want="$? $(echo "$out" | grep -o 'index out of bounds.*' | head -1)"; fi
  got=$(node run.js "$f" rust)
  total=$((total+1)); echo "$f | rustc: $want | ours: $got"
done
echo "C: $pass matched of $(ls c/t*.c | wc -l)"
