#!/usr/bin/env python3
"""Times the warm start of the release build.

usage: scripts/measure/startup.py <profile-dir> <runs> <out.json> [map]

Each run starts the app through run.sh on $WAYLAND_DISPLAY and records:
- shot_ms: exec to the first frame saved, with OPIUM_SCREENSHOT_AFTER=0. An upper bound of the
  first frame: it adds egui's read-back and the PNG's encoding. The app quits by itself.
- map_ms, with `map`: exec to the window of the app's own pid opened, as the compositor's event
  stream says it: Yuna's (`yuna msg subscribe`) inside agent-headless, Niri's (`niri msg
  event-stream`) on the owner's desktop, with the owner's go. The run is then ended by SIGTERM to its
  own pid; nothing is asked of the compositor.
The JSON holds the runs under "runs", and under "load" the machine and what other programs did
before and between the runs (load.py): one lasts too little for a reading of its own. Refuses to
start if an Opium already runs. Warm means the binary and the library's cache are
already in the page cache; a cold start needs root to drop it, and is not measured here.
"""
import glob
import json
import os
import statistics
import subprocess
import sys
import tempfile
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)  # `python3 -I` leaves this script's folder out
import load  # noqa: E402


def niri_socket(environment):
    """Niri's socket: named by the environment, or beside the display's, as `owner-desktop` gives
    the display alone. None without Niri."""
    if "NIRI_SOCKET" in environment:
        return environment["NIRI_SOCKET"]
    found = glob.glob(f"{environment.get('XDG_RUNTIME_DIR', '')}/niri.{environment.get('WAYLAND_DISPLAY')}.*.sock")
    return found[0] if found else None


def event_stream(environment):
    """The command that says each window opened, and its environment."""
    if "YUNA_SOCKET" in environment:
        return ["yuna", "msg", "--json", "subscribe", "window_opened"], environment
    socket = niri_socket(environment)
    if socket is None:
        sys.exit("map needs Yuna (run inside agent-headless) or Niri: neither one's socket was found")
    return ["niri", "msg", "--json", "event-stream"], {**environment, "NIRI_SOCKET": socket}


def opened_pids(line):
    """The pids whose window this line of either compositor's stream says is there."""
    try:
        event = json.loads(line)
        if event.get("kind") == "window_opened":  # Yuna
            return [event["pid"]]
        if "WindowsChanged" in event:  # Niri: every window, at the start
            return [window["pid"] for window in event["WindowsChanged"]["windows"]]
        if "WindowOpenedOrChanged" in event:  # Niri
            return [event["WindowOpenedOrChanged"]["window"]["pid"]]
    except (ValueError, KeyError, TypeError, AttributeError):
        pass
    return []


def watch_windows(stream, opened):
    for line in stream:
        moment = time.monotonic()
        for pid in opened_pids(line):
            opened.setdefault(pid, moment)


def watch_shot(stream, seen):
    for line in stream:
        if "screenshot saved" in line:
            seen["shot"] = time.monotonic()


def start_and_time(profile, use_map, shot, recorder):
    """One run: its times in milliseconds, None for what was not seen."""
    seen, opened, events = {}, {}, None
    if use_map:
        command, environment = event_stream(os.environ)
        events = subprocess.Popen(command, env=environment, stdout=subprocess.PIPE, text=True)
        events.stdout.readline()  # the stream is open once it says what is there already
        threading.Thread(target=watch_windows, args=(events.stdout, opened), daemon=True).start()
    extra = [] if use_map else [f"OPIUM_SCREENSHOT={shot}", "OPIUM_SCREENSHOT_AFTER=0"]
    start = time.monotonic()
    app = subprocess.Popen([os.path.join(HERE, "run.sh"), profile, *extra],
                           stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    recorder.running(app.pid)  # run.sh execs the app: its pid is the app's
    threading.Thread(target=watch_shot, args=(app.stderr, seen), daemon=True).start()
    try:
        if use_map:
            deadline = time.monotonic() + 20
            while app.pid not in opened and app.poll() is None and time.monotonic() < deadline:
                time.sleep(0.005)
            app.terminate()  # SIGTERM to the test instance's own pid
        app.wait(timeout=30)
    finally:
        recorder.running(None)
        if events:
            events.kill()
    return {
        "map_ms": milliseconds(start, opened.get(app.pid)),
        "shot_ms": milliseconds(start, seen.get("shot")),
    }


def milliseconds(start, moment):
    return None if moment is None else (moment - start) * 1000


def main():
    if subprocess.run(["pgrep", "-ax", "opium"]).returncode == 0:
        sys.exit("an Opium already runs: whose? (CONTRIBUTING.md, \"The owner's own window\")")
    profile, runs, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    use_map = len(sys.argv) > 4 and sys.argv[4] == "map"
    shots = tempfile.mkdtemp(prefix="opium-startup.")
    recorder = load.before_the_run()
    results = []
    for run in range(runs):
        result = start_and_time(profile, use_map, f"{shots}/start-{run}.png", recorder)
        results.append(result)
        print(run, {k: round(v, 1) if v else v for k, v in result.items()}, flush=True)
        time.sleep(2)
    summary = recorder.summary()
    with open(out, "w") as f:
        json.dump({"runs": results, "load": summary}, f, indent=1)
    for key in ("map_ms", "shot_ms"):
        values = sorted(r[key] for r in results if r[key] is not None)
        if values:
            print(f"{key}: median {statistics.median(values):.1f} min {values[0]:.1f} "
                  f"max {values[-1]:.1f} n {len(values)}")
    load.say(summary, "these runs")


if __name__ == "__main__":
    main()
