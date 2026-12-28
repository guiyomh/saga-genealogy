#!/usr/bin/env python3
"""Temporary, for trial.yml: build the test programs, run them N at a time, and print how long each part took."""

import json
import os
import queue
import subprocess
import sys
import threading
import time

label, sizes = sys.argv[1], [int(n) for n in sys.argv[2].split(",")]
start = time.time()
build = subprocess.run(
    ["cargo", "test", "--workspace", "--no-run", "--message-format=json"],
    stdout=subprocess.PIPE, text=True, check=True,
)
print(f"TRIAL {label}: build {time.time() - start:.0f} s", flush=True)
programs = []
for line in build.stdout.splitlines():
    message = json.loads(line)
    if message.get("profile", {}).get("test") and message.get("executable"):
        programs.append((os.path.dirname(message["manifest_path"]), message["executable"]))
failed = False
for size in sizes:
    waiting = queue.Queue()
    for program in programs:
        waiting.put(program)
    results = []

    def work():
        while True:
            try:
                folder, program = waiting.get_nowait()
            except queue.Empty:
                return
            done = subprocess.run(
                [program], cwd=folder, env=dict(os.environ, CARGO_MANIFEST_DIR=folder),
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace",
            )
            results.append((program, done.returncode, done.stdout))

    before, start = os.times(), time.time()
    threads = [threading.Thread(target=work) for _ in range(size)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    wall, after = time.time() - start, os.times()
    cpu = after.children_user + after.children_system - before.children_user - before.children_system
    bad = [(program, out) for program, code, out in results if code]
    print(f"TRIAL {label}: {size} at a time: run {wall:.0f} s, cpu {cpu:.0f} s, {len(results)} programs, {len(bad)} failed", flush=True)
    for program, out in bad:
        failed = True
        print(f"TRIAL FAILED {program}\n{out[-3000:]}", flush=True)
sys.exit(failed)
