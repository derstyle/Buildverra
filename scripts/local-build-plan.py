"""Local build resource planning. No installs, uploads, global environment changes or cache deletion."""
import argparse
import ctypes
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import unittest

GIB = 1024 ** 3

def choose_jobs(logical, available_ram, profile, parallel_runners=1):
    parallel_runners = max(1, parallel_runners)
    logical = max(1, logical // parallel_runners)
    if profile == "maximum":
        cpu_budget, reserve = logical, 1 * GIB
    elif profile == "background":
        cpu_budget, reserve = max(1, logical // 2), 3 * GIB
    elif profile == "balanced":
        cpu_budget, reserve = max(1, logical - 2), 2 * GIB
    else:
        raise ValueError("Unknown performance profile")
    # Conservative estimate, not a hard memory limit. Linkers can need more.
    memory_budget = max(1, (max(0, available_ram - reserve) * 2) // (3 * GIB * parallel_runners))
    return max(1, min(cpu_budget, memory_budget))

def available_memory():
    if os.name != "nt":
        raise RuntimeError("The self-build requires Windows")
    class MEMORYSTATUSEX(ctypes.Structure):
        _fields_ = [("length", ctypes.c_ulong), ("load", ctypes.c_ulong),
                    ("total_phys", ctypes.c_ulonglong), ("avail_phys", ctypes.c_ulonglong),
                    ("total_page", ctypes.c_ulonglong), ("avail_page", ctypes.c_ulonglong),
                    ("total_virtual", ctypes.c_ulonglong), ("avail_virtual", ctypes.c_ulonglong),
                    ("avail_extended", ctypes.c_ulonglong)]
    state = MEMORYSTATUSEX()
    state.length = ctypes.sizeof(state)
    if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(state)):
        raise OSError("Cannot measure available RAM")
    return state.avail_phys

def cache_key(root, runner_name, rust_version):
    digest = hashlib.sha256()
    for part in (runner_name, rust_version, "native-windows-x64-msvc-cache-v1"):
        digest.update(part.encode("utf-8") + b"\0")
    for rel in ("Cargo.lock", "apps/desktop/src-tauri/Cargo.lock"):
        path = root / rel
        if not path.is_file():
            raise FileNotFoundError(rel)
        digest.update(path.read_bytes())
    return digest.hexdigest()[:20]

def plan(profile, root, env_file, parallel_runners=1):
    root = root.resolve()
    temp = Path(os.environ["RUNNER_TEMP"]).resolve()
    home = Path.home()
    rust = subprocess.check_output(["rustc", "-vV"], text=True)
    if not re.search(r"^host: x86_64-pc-windows-msvc\s*$", rust, re.M):
        raise RuntimeError("Expected Windows x64 MSVC Rust toolchain")
    key = cache_key(root, os.environ["RUNNER_NAME"], rust)
    cache = home / ".buildverra" / "cache" / "self-build" / key
    warm = (cache / "workspace-target").is_dir() and (cache / "desktop-target").is_dir()
    # Reserve headroom on the volume(s) actually used, rather than total disk space.
    # These are conservative estimates, not measured package requirements.
    same_volume = os.path.splitdrive(str(temp))[0].lower() == os.path.splitdrive(str(home))[0].lower()
    target_min = 10 if warm else 20
    checks = [(home, target_min)] if same_volume else [(home, target_min - 3), (temp, 3)]
    for directory, minimum in checks:
        free = shutil.disk_usage(directory).free / GIB
        print(f"Disk {directory.anchor}: {free:.1f} GiB free; estimated headroom {minimum} GiB")
        if free < minimum:
            raise RuntimeError(f"Insufficient free space on {directory.anchor}; no files deleted")
    memory = available_memory()
    logical = os.cpu_count() or 1
    jobs = choose_jobs(logical, memory, profile, parallel_runners)
    print(f"Planned concurrent builds: {parallel_runners}; limits are advisory, not a system-wide scheduler.")
    print(f"Profile: {profile}; logical processors: {logical}; available RAM: {memory/GIB:.1f} GiB")
    print(f"Cargo parallel jobs: {jobs}; cache: {'present' if warm else 'cold'}")
    print(f"Cache directory: {cache}")
    print("Cache presence is not a cache-hit measurement. Cargo validates fingerprints before reuse.")
    print("No cache cleanup or tool installation is performed by this build.")
    cache.mkdir(parents=True, exist_ok=True)
    with env_file.open("a", encoding="utf-8") as file:
        file.write(f"BUILDVERRA_CACHE_ROOT={cache}\nCARGO_BUILD_JOBS={jobs}\nRUST_TEST_THREADS={jobs}\n")
    return 0

class PlanTests(unittest.TestCase):
    def test_cpu_profiles(self):
        self.assertEqual(choose_jobs(8, 24 * GIB, "maximum"), 8)
        self.assertEqual(choose_jobs(8, 24 * GIB, "balanced"), 6)
        self.assertEqual(choose_jobs(8, 24 * GIB, "background"), 4)
    def test_memory_budget(self):
        self.assertEqual(choose_jobs(8, 5 * GIB, "balanced"), 2)
        self.assertEqual(choose_jobs(8, 0, "maximum"), 1)
    def test_parallel_budget(self):
        self.assertEqual(choose_jobs(8, 24 * GIB, "maximum", 2), 4)
        self.assertEqual(choose_jobs(8, 24 * GIB, "balanced", 2), 2)
    def test_bad_profile(self):
        with self.assertRaises(ValueError):
            choose_jobs(8, 10 * GIB, "invalid")

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--test", action="store_true")
    parser.add_argument("--profile", choices=["background", "balanced", "maximum"], default="balanced")
    parser.add_argument("--parallel-runners", type=int, choices=range(1, 11), default=1)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument("--env-file", type=Path)
    args = parser.parse_args()
    if args.test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(PlanTests)
        sys.exit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
    if not args.env_file:
        parser.error("--env-file required")
    sys.exit(plan(args.profile, args.root, args.env_file, args.parallel_runners))
