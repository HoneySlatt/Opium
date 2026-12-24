#!/usr/bin/env python3
"""Checks how load.py reads the machine's load, and which runs it calls disturbed.

usage: python3 -I scripts/measure/test_load.py       run by scripts/check.sh

The parsers are given /proc's own lines; one test reads this machine for a second or two, and holds
only what is true of any machine, loaded or not.
"""
import io
import os
import sys
import tempfile
import time
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))  # `python3 -I` leaves it out
import load  # noqa: E402


def part(cores=0.1, gpu=2.0):
    """A summary's `before` or `during`; None for a figure that could not be read."""
    return {"seconds": 3, "other_cores": cores and {"mean": cores, "max": cores},
            "gpu_busy_percent": gpu and {"mean": gpu, "max": gpu}}


class Ticks(unittest.TestCase):
    def test_the_processors_work_is_all_but_idle_and_iowait_and_counts_a_guest_once(self):
        # user nice system idle iowait irq softirq steal guest guest_nice
        stat = "cpu  100 10 50 9000 800 5 6 7 40 3\ncpu0 1 1 1 1 1 1 1 1 1 1\n"
        self.assertEqual(load.busy_ticks(stat), 100 + 10 + 50 + 5 + 6 + 7)

    def test_a_process_whose_name_holds_spaces_and_a_parenthesis_is_read(self):
        stat = "42 (a) b (c) S 1 42 42 0 -1 4194560 100 0 0 0 30 12 9 9 20 0 8 0 1234 0 0"
        self.assertEqual(load.process_ticks(stat), 42)

    def test_the_measured_processs_own_work_is_not_counted_among_the_others(self):
        self.assertEqual(load.other_cores(3 * load.TICKS, 1 * load.TICKS, 2.0), 1.0)
        # /proc rounds the two apart: never less than none.
        self.assertEqual(load.other_cores(1, 2, 1.0), 0)


class Disturbed(unittest.TestCase):
    def test_a_machine_at_rest_disturbs_nothing(self):
        self.assertEqual(load.disturbed(part(), part()), [])

    def test_a_build_disturbs_before_and_during(self):
        self.assertIn("before the run", load.disturbed(part(cores=7.5), part())[0])
        self.assertIn("during the run", load.disturbed(part(), part(cores=7.5))[0])

    def test_the_gpu_counts_before_the_run_only_as_the_app_draws_during_it(self):
        self.assertEqual(len(load.disturbed(part(gpu=60.0), part())), 1)
        self.assertEqual(load.disturbed(part(), part(gpu=60.0)), [])

    def test_the_bounds_themselves_are_allowed(self):
        self.assertEqual(load.disturbed(part(load.OTHER_CORES, load.GPU_BEFORE), part()), [])

    def test_a_machine_without_a_readable_gpu_or_a_run_without_a_before_is_judged_on_the_rest(self):
        self.assertEqual(load.disturbed(part(None, None), part(gpu=None)), [])
        self.assertEqual(len(load.disturbed(part(None, None), part(cores=3.0, gpu=None))), 1)


class ARecorder(unittest.TestCase):
    def test_it_reads_this_machine_while_a_process_runs(self):
        recorder = load.Recorder()
        recorder.running(os.getpid())
        time.sleep(2.5)
        summary = recorder.summary()
        self.assertGreaterEqual(summary["during"]["seconds"], 1)
        self.assertLessEqual(summary["during"]["other_cores"]["max"], os.cpu_count() + 1)
        self.assertEqual(summary["machine"]["threads"], os.cpu_count())

    def test_a_build_beside_the_app_is_counted_and_the_run_called_disturbed(self):
        # 4 cores busy, whatever the time between two readings.
        # No GPU: this machine's own may be busy with a game.
        with mock.patch.object(load, "busy_ticks", side_effect=lambda stat: time.monotonic() * 4 * load.TICKS), \
             mock.patch.object(load, "gpu_device", return_value=None):
            recorder = load.Recorder()
            time.sleep(1.3)
            summary = recorder.summary()
        self.assertAlmostEqual(summary["before"]["other_cores"]["mean"], 4.0, delta=0.1)
        self.assertEqual(len(summary["disturbed"]), 1)
        with mock.patch.object(load.sys, "stderr", io.StringIO()) as said:
            load.say(summary, "run 3")
            self.assertIn("DISTURBED, run 3", said.getvalue())

    def test_the_app_measured_is_taken_out_of_what_the_others_do(self):
        with mock.patch.object(load, "busy_ticks", side_effect=lambda stat: time.monotonic() * 4 * load.TICKS), \
             mock.patch.object(load, "process_ticks", side_effect=lambda stat: time.monotonic() * load.TICKS):
            recorder = load.Recorder()
            recorder.running(os.getpid())
            time.sleep(2.5)
            summary = recorder.summary()
        self.assertAlmostEqual(summary["during"]["other_cores"]["mean"], 3.0, delta=0.1)

    def test_the_card_is_read_rather_than_the_processors_own_gpu(self):
        with tempfile.TemporaryDirectory(prefix="opium-load-test.") as folder:
            for name, memory in (("built-in", 512), ("card", 16384)):
                os.mkdir(f"{folder}/{name}")
                for file, value in (("gpu_busy_percent", 5), ("mem_info_vram_total", memory)):
                    with open(f"{folder}/{name}/{file}", "w") as out:
                        out.write(f"{value}\n")
            with mock.patch.object(load.glob, "glob", return_value=[f"{folder}/card", f"{folder}/built-in"]), \
                 mock.patch.dict(os.environ):
                os.environ.pop("GPU_DEVICE", None)
                self.assertEqual(load.gpu_device(), f"{folder}/card")

    def test_a_quiet_run_says_nothing(self):
        with mock.patch.object(load.sys, "stderr", io.StringIO()) as said:
            load.say({"disturbed": []})
            self.assertEqual(said.getvalue(), "")

    def test_a_process_that_ended_leaves_no_sample_and_no_error(self):
        recorder = load.Recorder()
        recorder.running(2**22 + 1)  # above the kernel's highest pid
        time.sleep(1.2)
        self.assertEqual(recorder.summary()["during"]["seconds"], 0)


if __name__ == "__main__":
    unittest.main()
