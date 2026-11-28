#!/usr/bin/env python3

import argparse
import csv
import datetime
import os
import shutil
import statistics
import subprocess
from pathlib import Path


root = Path(__file__).resolve().parent.parent
stage_names = ["serial", "stateless", "read_only", "format", "six_pass"]
default_commits = [
    "212951fd2",
    "f155abc30",
    "de42dad69",
    "236df25be",
    "56f448061",
]
workloads = {
    "wasmi": ("wasmi", "wasmi-0.35.0"),
    "syn": ("syn", "syn-2.0.71"),
}


def run(command, cwd, **kwargs):
    print("  $ " + " ".join(str(part) for part in command), flush=True)
    return subprocess.run(command, cwd=cwd, check=True, **kwargs)


def git_output(*arguments):
    return subprocess.check_output(["git", *arguments], cwd=root, text=True).strip()


def build_drivers(worktree, commits, driver_dir, build_jobs):
    drivers = {}
    for name, revision in zip(stage_names, commits):
        driver = driver_dir / f"clippy-driver-{name}"
        if driver.is_file():
            print(f"\nReusing the {name} driver")
            drivers[name] = driver
            continue

        commit = git_output("rev-parse", revision)
        print(f"\nBuilding {name} ({commit[:12]})")
        run(["git", "checkout", "--detach", "--force", commit], worktree)
        run(
            [
                "cargo",
                "build",
                "--release",
                "--locked",
                "--jobs",
                str(build_jobs),
                "--bin",
                "clippy-driver",
            ],
            worktree,
        )
        shutil.copy2(worktree / "target/release/clippy-driver", driver)
        drivers[name] = driver
    return drivers


def prepare_workload(worktree, run_dir, name):
    crate_name, source_name = workloads[name]
    source_dir = worktree / "target/lintcheck/sources" / source_name
    if not source_dir.is_dir():
        print(f"\nPreparing {name}")
        run(["cargo", "lintcheck", "--perf", "--only", name], worktree)

    args_file = run_dir / f"{name}.argv"
    capture_target = run_dir / "capture-targets" / name
    environment = {
        **os.environ,
        "CARGO_INCREMENTAL": "0",
        "CARGO_TARGET_DIR": str(capture_target),
        "CAPTURE_CRATE": crate_name,
        "CAPTURE_ARGS": str(args_file),
        "RUSTC_WRAPPER": str(root / "reprod/capture-rustc.sh"),
    }
    print(f"\nCapturing the {name} compiler command")
    run(
        ["cargo", "check", "--lib", "--all-features", "--quiet"],
        source_dir,
        env=environment,
    )
    if not args_file.is_file():
        raise RuntimeError(f"cargo did not compile the {crate_name} library")
    return source_dir, args_file


def read_argv(path):
    return [part.decode() for part in path.read_bytes().split(b"\0") if part]


def duration(path):
    with path.open(newline="") as source:
        for row in csv.reader(source):
            if len(row) > 2 and row[2] == "duration_time":
                return int(row[0])
    raise RuntimeError(f"perf did not record duration_time in {path}")


def measure(source_dir, argv_file, driver, stat_file, frontend_jobs, toolchain_lib):
    argv = read_argv(argv_file)
    argv[0] = str(driver)
    argv.extend(["--jobs-frontend", str(frontend_jobs)])
    environment = {
        **os.environ,
        "CLIPPY_ARGS": "__CLIPPY_HACKERY__".join(
            [
                "--cap-lints=allow",
                "--force-warn=clippy::all",
                "--force-warn=clippy::pedantic",
            ]
        ),
        "LD_LIBRARY_PATH": str(toolchain_lib)
        + (":" + os.environ["LD_LIBRARY_PATH"] if "LD_LIBRARY_PATH" in os.environ else ""),
    }
    subprocess.run(
        [
            "perf",
            "stat",
            "-x,",
            "-e",
            "duration_time",
            "-o",
            str(stat_file),
            "--",
            *argv,
        ],
        cwd=source_dir,
        env=environment,
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    return duration(stat_file)


def print_summary(rows):
    samples = {}
    for row in rows:
        samples.setdefault((row["workload"], row["stage"]), []).append(
            int(row["duration_ns"])
        )

    print("\nNormalized wall time (serial = 100%)")
    print("workload | " + " | ".join(stage_names))
    print("---------+" + "+".join("-" * (len(name) + 2) for name in stage_names))
    for workload in dict.fromkeys(row["workload"] for row in rows):
        baseline = statistics.mean(samples[(workload, "serial")])
        values = [
            f"{100 * statistics.mean(samples[(workload, stage)]) / baseline:6.1f}"
            for stage in stage_names
        ]
        print(f"{workload:<8} | " + " | ".join(values))


parser = argparse.ArgumentParser(
    description="Reproduce the module-level parallelism wall-time results."
)
parser.add_argument(
    "--commits",
    nargs=5,
    default=default_commits,
    metavar=("SERIAL", "STATELESS", "READ_ONLY", "FORMAT", "SIX_PASS"),
    help="the five cumulative versions shown in the module-parallelism figure",
)
parser.add_argument("--workloads", nargs="*", choices=workloads, default=list(workloads))
parser.add_argument("--runs", type=int, default=5)
parser.add_argument("--frontend-jobs", type=int, default=4)
parser.add_argument("--build-jobs", type=int, default=1)
parser.add_argument(
    "--resume",
    type=Path,
    help="continue an interrupted run from its target/benchmark directory",
)
args = parser.parse_args()

if args.resume:
    run_dir = args.resume.resolve()
else:
    stamp = datetime.datetime.now().strftime("%Y-%m-%d_%H-%M-%S")
    run_dir = root / "target/benchmark" / f"module-{stamp}"
worktree = run_dir / "worktree"
driver_dir = run_dir / "drivers"
stat_dir = run_dir / "perf-stat"
driver_dir.mkdir(parents=True, exist_ok=True)
stat_dir.mkdir(exist_ok=True)

first_commit = git_output("rev-parse", args.commits[0])
sysroot = subprocess.check_output(
    ["rustc", "--print", "sysroot"], cwd=root, text=True
).strip()
toolchain_lib = Path(sysroot) / "lib"
if args.resume:
    print(f"Continuing {run_dir}")
    if not (worktree / ".git").exists():
        run(["git", "worktree", "add", "--detach", str(worktree), first_commit], root)
        shutil.copy2(root / "reprod/Cargo.lock", worktree / "Cargo.lock")
else:
    run(["git", "worktree", "add", "--detach", str(worktree), first_commit], root)
    shutil.copy2(root / "reprod/Cargo.lock", worktree / "Cargo.lock")

rows = []
csv_path = run_dir / "results.csv"
completed = False
try:
    drivers = build_drivers(worktree, args.commits, driver_dir, args.build_jobs)
    run(["git", "checkout", "--detach", "--force", first_commit], worktree)
    prepared = {
        name: prepare_workload(worktree, run_dir, name) for name in args.workloads
    }

    print("\nWarming each driver")
    for workload, (source_dir, argv_file) in prepared.items():
        for stage in stage_names:
            measure(
                source_dir,
                argv_file,
                drivers[stage],
                stat_dir / f"warm-{workload}-{stage}.stat",
                args.frontend_jobs,
                toolchain_lib,
            )

    with csv_path.open("w", newline="") as output:
        writer = csv.DictWriter(
            output,
            fieldnames=["workload", "stage", "round", "duration_ns"],
        )
        writer.writeheader()
        for workload, (source_dir, argv_file) in prepared.items():
            print(f"\nMeasuring {workload}")
            for round_number in range(1, args.runs + 1):
                order = stage_names if round_number % 2 else list(reversed(stage_names))
                for stage in order:
                    elapsed = measure(
                        source_dir,
                        argv_file,
                        drivers[stage],
                        stat_dir / f"{workload}-{stage}-{round_number}.stat",
                        args.frontend_jobs,
                        toolchain_lib,
                    )
                    row = {
                        "workload": workload,
                        "stage": stage,
                        "round": round_number,
                        "duration_ns": elapsed,
                    }
                    writer.writerow(row)
                    output.flush()
                    rows.append(row)
                    print(
                        f"  {round_number}/{args.runs}  {stage:<9} {elapsed / 1e9:.3f} s",
                        flush=True,
                    )
    completed = True
finally:
    if completed:
        run(["git", "worktree", "remove", "--force", str(worktree)], root)
    else:
        print(f"\nRun interrupted; continue it with --resume {run_dir}")

print_summary(rows)
print(f"\nRaw results: {csv_path}")
