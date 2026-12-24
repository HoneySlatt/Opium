#!/usr/bin/env python3
"""Records the load that other programs put on the machine, before and while a measure runs.

usage: scripts/measure/load.py <seconds>      prints the machine and its load now, as JSON

A game, a build or another session falsifies a timed measure. The measuring scripts import this
file: they wait BEFORE_SECONDS on a `Recorder` before they start the app, tell it the app's pid,
and keep its `summary()` in their JSON, under "load":
- machine: the processor, its threads, the memory, the GPU and the kernel: figures of two machines
  are never compared as a before and an after;
- before and during: without the app and with it. The processor time of the other programs, in cores
  (1.0 is one core kept busy), from /proc/stat less the measured process's own, the compositor's and
  the scripts' counted among the others'; and the GPU's busy share in percent, which counts the
  measured app's own drawing in `during`. A script handed an app already running has no `before`;
- disturbed: why the run does not stand with the others, empty if it does. The bounds are
  OTHER_CORES, before and during, and GPU_BEFORE, before only.

Read once a second, so that the reading itself weighs nothing. Python's standard library alone.
"""
import glob
import json
import os
import platform
import statistics
import sys
import threading
import time

BEFORE_SECONDS = 3
# More than one core kept busy by others: a build or a game, not a desktop at rest.
OTHER_CORES = 1.0
# A GPU already this busy, in percent, before the app starts: a game or a video.
GPU_BEFORE = 20.0
TICKS = os.sysconf("SC_CLK_TCK")


def busy_ticks(stat):
    """The ticks every processor spent working, from /proc/stat's text: all but idle and iowait.
    A guest's time is within the user's, and counted once."""
    fields = [int(value) for value in stat.split("\n", 1)[0].split()[1:9]]
    return sum(fields) - fields[3] - fields[4]


def process_ticks(stat):
    """A process's own ticks, user and system, from /proc/<pid>/stat's text."""
    fields = stat[stat.rindex(")") + 2 :].split()
    return int(fields[11]) + int(fields[12])


def other_cores(busy, own, seconds):
    """The cores the other programs kept busy: every processor's ticks less the process's own."""
    return max(0, busy - own) / TICKS / seconds


def read(path):
    with open(path) as file:
        return file.read()


def gpu_device():
    """The AMD GPU to read, or None: GPU_DEVICE's, else the one with the most memory of its own,
    as a processor's built-in GPU is one too."""
    if "GPU_DEVICE" in os.environ:
        return os.environ["GPU_DEVICE"]
    found = []
    for device in glob.glob("/sys/class/drm/card*/device"):
        if os.path.exists(f"{device}/gpu_busy_percent"):
            try:
                found.append((int(read(f"{device}/mem_info_vram_total")), device))
            except (OSError, ValueError):
                continue
    return max(found)[1] if found else None


def machine(device):
    model = next((line.split(":", 1)[1].strip() for line in read("/proc/cpuinfo").splitlines()
                  if line.startswith("model name")), platform.machine())
    kilobytes = int(next(line for line in read("/proc/meminfo").splitlines()
                         if line.startswith("MemTotal")).split()[1])
    gpu = None
    if device:
        try:
            gpu = " ".join(read(f"{device}/{name}").strip() for name in ("vendor", "device"))
        except OSError:
            gpu = device
    return {"processor": model, "threads": os.cpu_count(), "memory_gib": round(kilobytes / 2**20, 1),
            "gpu": gpu, "kernel": platform.release()}


def spread(values):
    if not values:
        return None
    return {"mean": round(statistics.fmean(values), 2), "max": round(max(values), 2)}


def disturbed(before, during):
    """Why other programs' load falsifies the run, from the two summaries; empty if it does not."""
    reasons = []
    for name, part in (("before", before), ("during", during)):
        cores = part["other_cores"]
        if cores and cores["mean"] > OTHER_CORES:
            reasons.append(f"other programs kept {cores['mean']} cores busy {name} the run")
    gpu = before["gpu_busy_percent"]
    if gpu and gpu["mean"] > GPU_BEFORE:
        reasons.append(f"the GPU was {gpu['mean']} % busy before the run")
    return reasons


class Recorder:
    """Reads the load once a second from its making until `summary`, which stops it."""

    def __init__(self):
        self._device = gpu_device()
        self._pid = None
        self._samples = []  # (during the run, other programs' cores, GPU percent or None)
        self._stop = threading.Event()
        self._average = os.getloadavg()
        self._thread = threading.Thread(target=self._watch, daemon=True)
        self._thread.start()

    def running(self, pid):
        """The app started: what follows is during the run, less the time of `pid` itself. None once
        it ended: what follows counts as before the next run."""
        self._pid = pid

    def _own_ticks(self, pid):
        try:
            return process_ticks(read(f"/proc/{pid}/stat")) if pid else 0
        except (OSError, ValueError):
            return None  # it ended

    def _watch(self):
        pid = self._pid
        moment, busy, own = time.monotonic(), busy_ticks(read("/proc/stat")), self._own_ticks(pid)
        while not self._stop.wait(1.0):
            now_pid = self._pid
            now, now_busy = time.monotonic(), busy_ticks(read("/proc/stat"))
            now_own = self._own_ticks(now_pid)
            # The second in which the app started or ended holds a part of each side: left out.
            if now_pid == pid and own is not None and now_own is not None:
                others = other_cores(now_busy - busy, now_own - own, now - moment)
                self._samples.append((pid is not None, others, self._gpu()))
            pid, moment, busy, own = now_pid, now, now_busy, now_own

    def _gpu(self):
        try:
            return int(read(f"{self._device}/gpu_busy_percent")) if self._device else None
        except (OSError, ValueError):
            return None

    def summary(self):
        self._stop.set()
        self._thread.join()
        parts = {}
        for name, wanted in (("before", False), ("during", True)):
            samples = [sample for sample in self._samples if sample[0] == wanted]
            parts[name] = {
                "seconds": len(samples),
                "other_cores": spread([cores for _, cores, _ in samples]),
                "gpu_busy_percent": spread([gpu for _, _, gpu in samples if gpu is not None]),
            }
        return {"machine": machine(self._device), **parts,
                "load_average": {"before": self._average, "after": os.getloadavg()},
                "disturbed": disturbed(parts["before"], parts["during"])}


def before_the_run():
    """A recorder that has read the load for BEFORE_SECONDS, the app not started yet."""
    recorder = Recorder()
    time.sleep(BEFORE_SECONDS + 0.5)
    return recorder


def say(summary, name="this run"):
    """Says on standard error that a run was disturbed, if it was."""
    if summary["disturbed"]:
        print(f"DISTURBED, {name}: {'; '.join(summary['disturbed'])}: measure it again, or say so "
              "beside its figures", file=sys.stderr)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: scripts/measure/load.py <seconds>")
    recorder = Recorder()
    time.sleep(float(sys.argv[1]) + 0.5)
    summary = recorder.summary()
    print(json.dumps(summary, indent=1))
    say(summary, "the machine now")
