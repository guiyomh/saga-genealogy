#!/usr/bin/env python3
"""Run the test programs of the workspace, several at a time.

`cargo test` runs them one after the other, and many of them keep one core busy while the others wait. The tests of one program stay together, in one process: they share Gramps' example tree, imported once (`saga_xml::example`). The examples in the documentation are not test programs: `cargo test --doc` runs them.
"""

import json
import os
import queue
import subprocess
import sys
import threading
import time

AT_ONCE = 4

sys.stdout.reconfigure(encoding="utf-8", errors="replace")
start = time.time()
build = subprocess.run(
    ["cargo", "test", "--workspace", "--no-run", "--message-format=json-render-diagnostics"],
    stdout=subprocess.PIPE, encoding="utf-8",
)
if build.returncode:
    sys.exit(build.returncode)
programs = queue.Queue()
for line in build.stdout.splitlines():
    message = json.loads(line)
    if message.get("reason") == "compiler-artifact" and message["profile"]["test"] and message["executable"]:
        programs.put((os.path.dirname(message["manifest_path"]), message["target"]["name"], message["executable"]))
count = programs.qsize()
if not count:
    sys.exit("no test program was built")
built = time.time()
print(f"{count} test programs built in {built - start:.0f} s", flush=True)

failed, printing = [], threading.Lock()


def work():
    while True:
        try:
            folder, name, program = programs.get_nowait()
        except queue.Empty:
            return
        title, begun = f"{os.path.basename(folder)} {name}", time.time()
        # As cargo does: from the folder of the crate, named in the environment.
        try:
            done = subprocess.run(
                [program], cwd=folder, env=dict(os.environ, CARGO_MANIFEST_DIR=folder),
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding="utf-8", errors="replace",
            )
            code, output = done.returncode, done.stdout
        except OSError as error:
            code, output = 1, str(error)
        with printing:
            if code:
                failed.append(title)
                print(f"FAILED {title}, exit code {code}\n{output}", flush=True)
            else:
                print(f"::group::{title}, {time.time() - begun:.1f} s\n{output}\n::endgroup::", flush=True)


threads = [threading.Thread(target=work) for _ in range(AT_ONCE)]
for thread in threads:
    thread.start()
for thread in threads:
    thread.join()
print(f"{count} test programs run in {time.time() - built:.0f} s, {len(failed)} failed")
for title in failed:
    print(f"::error::Failed: {title}")
sys.exit(bool(failed))
