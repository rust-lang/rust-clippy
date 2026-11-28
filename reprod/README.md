# Reproducing the Results

Run all commands from the repository root. The artifact requires Docker and
Git. Build the image with:

```bash
./dockerbuild.sh
```

The image contains Python 3, Linux `perf`, and the Rust toolchain used for the
report. The scripts build the required Clippy revisions in temporary Git
worktrees, so no separate Clippy build is needed.

## 1. Lint-level Optimizations

The main figure compares the baseline, the three notable lint optimizations,
the remaining lint optimizations, and module-level parallelism:

```bash
./dockerrun.sh ./reprod/benchmark.py --commits \
  eac18ecb1 3c4d3a631 a3634e969 0c951e814 212951fd2 0a15312ca
```

The script runs `wasmi`, `syn`, `regex`, and `rayon` five times. It reports the
lint instruction increment, normalized to the baseline for each workload.

## 2. Module-level Parallelism

The parallelism figure compares the serial version, stateless module passes,
read-only configuration passes, five formatting passes, and the rejected
six-pass experiment:

```bash
./dockerrun.sh ./reprod/module_parallelism.py
```

The script runs `wasmi` and `syn` five times and reports wall time normalized
to the serial version. 

