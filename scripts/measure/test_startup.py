#!/usr/bin/env python3
"""Checks that startup.py finds a window's opening in Yuna's and in Niri's event streams.

usage: python3 -I scripts/measure/test_startup.py       run by scripts/check.sh

The lines are those the two compositors sent on 2026-12-24 (Yuna, niri 26.04), shortened.
"""
import os
import sys
import tempfile
import time
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))  # `python3 -I` leaves it out
import startup  # noqa: E402


class OpenedPids(unittest.TestCase):
    def test_yuna_says_the_window_that_opened(self):
        line = '{"app_id":"opium","kind":"window_opened","pid":4242,"window":1}'
        self.assertEqual(startup.opened_pids(line), [4242])

    def test_niri_says_the_windows_there_and_the_one_that_opened(self):
        there = '{"WindowsChanged":{"windows":[{"id":1,"app_id":"foot","pid":7},{"id":2,"app_id":null,"pid":8}]}}'
        opened = '{"WindowOpenedOrChanged":{"window":{"id":3,"app_id":"opium","pid":4242}}}'
        self.assertEqual(startup.opened_pids(there), [7, 8])
        self.assertEqual(startup.opened_pids(opened), [4242])

    def test_other_events_and_broken_lines_say_nothing(self):
        for line in ('{"kind":"synced"}', '{"WindowClosed":{"id":3}}', '{"WindowOpenedOrChanged":{}}',
                     '{"WindowsChanged":null}', "[1]", "", "{"):
            self.assertEqual(startup.opened_pids(line), [], line)


class Watching(unittest.TestCase):
    def test_a_window_is_noted_once_with_when_it_was_first_seen(self):
        line = '{"kind":"window_opened","pid":4242}'
        opened, before = {}, time.monotonic()
        startup.watch_windows(["{\"kind\":\"synced\"}", line], opened)
        first = opened[4242]
        self.assertTrue(before <= first <= time.monotonic())
        startup.watch_windows([line], opened)
        self.assertEqual(opened, {4242: first})

    def test_the_capture_is_seen_in_the_apps_own_words(self):
        seen = {}
        startup.watch_shot(["media controls unavailable\n"], seen)
        self.assertEqual(seen, {})
        startup.watch_shot(["screenshot saved to /tmp/shot.png\n"], seen)
        self.assertIn("shot", seen)

    def test_times_are_in_milliseconds_and_none_for_what_was_not_seen(self):
        self.assertEqual(startup.milliseconds(10.0, 10.25), 250.0)
        self.assertIsNone(startup.milliseconds(10.0, None))


class Main(unittest.TestCase):
    def test_it_refuses_to_start_beside_an_opium(self):
        found = mock.Mock(returncode=0)
        with mock.patch.object(startup.subprocess, "run", return_value=found), \
             mock.patch.object(startup.load, "before_the_run", side_effect=AssertionError("it went on")), \
             mock.patch.object(startup.sys, "argv", ["startup.py", "profile", "1", "out.json"]):
            with self.assertRaisesRegex(SystemExit, "an Opium already runs"):
                startup.main()


class Streams(unittest.TestCase):
    def test_yuna_comes_first_as_agent_headless_runs_it_on_the_owners_session(self):
        command, _ = startup.event_stream({"YUNA_SOCKET": "/run/yuna", "NIRI_SOCKET": "/run/niri"})
        self.assertEqual(command[0], "yuna")

    def test_niris_socket_is_found_beside_the_displays(self):
        with tempfile.TemporaryDirectory(prefix="opium-startup-test.") as folder:
            socket = f"{folder}/niri.wayland-1.123.sock"
            open(socket, "w").close()
            _, environment = startup.event_stream({"XDG_RUNTIME_DIR": folder, "WAYLAND_DISPLAY": "wayland-1"})
            self.assertEqual(environment["NIRI_SOCKET"], socket)
            with self.assertRaises(SystemExit):
                startup.event_stream({"XDG_RUNTIME_DIR": folder, "WAYLAND_DISPLAY": "wayland-2"})


if __name__ == "__main__":
    unittest.main()
