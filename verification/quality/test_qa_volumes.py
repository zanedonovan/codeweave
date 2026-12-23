"""A second filesystem sample must use the named target map, not the last du group."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from qa_volumes import monitor


class VolumeObservation(unittest.TestCase):
    def test_preflight_then_finished_use_the_same_target_map(self):
        with tempfile.TemporaryDirectory() as name:
            base = Path(name)
            root, scratch = base / "run", base / "overflow"
            root.mkdir()
            scratch.mkdir()
            stage = root / "resource-stage"
            stage.write_text("preflight")
            output = root / "sample.json"
            with patch("qa_volumes.time.sleep", side_effect=lambda _: stage.write_text("finished")):
                monitor(root, scratch, output)
            data = json.loads(output.read_bytes())
            self.assertEqual(data["samples"], 2)
            self.assertEqual(data["start"]["targets"], data["terminal"]["targets"])
            self.assertEqual(set(data["stage_intervals"]), {"preflight", "finished"})
            self.assertEqual(set(data["per_stage_low_water"]["finished"]), set(data["filesystems"]))

    def test_linker_process_can_exit_while_reading_comm(self):
        class Exited:
            def read_text(self):
                raise ProcessLookupError(3, "No such process")

        with tempfile.TemporaryDirectory() as name:
            base = Path(name)
            root, scratch = base / "run", base / "overflow"
            root.mkdir()
            scratch.mkdir()
            stage = root / "resource-stage"
            stage.write_text("helper-build")
            output = root / "sample.json"
            with patch.object(Path, "glob", return_value=[Exited()]), patch(
                "qa_volumes.time.sleep", side_effect=lambda _: stage.write_text("finished")
            ):
                monitor(root, scratch, output)
            data = json.loads(output.read_bytes())
            self.assertIn("helper-build", data["per_stage_low_water"])
            self.assertEqual(data["last_observed_linker"], {})
