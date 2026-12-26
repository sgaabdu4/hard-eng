import json
import unittest
from pathlib import Path

from sailings import page

DATA = json.loads((Path(__file__).parent.parent / "timetable.json").read_text())


class PageTest(unittest.TestCase):
    def test_every_sailing_has_a_row(self):
        self.assertEqual(page(DATA).count("<tr>"), len(DATA["sailings"]))

    def test_low_tide_is_marked(self):
        self.assertIn("<td>12:05</td><td>Saltholm</td><td>No cars: low tide</td>", page(DATA))


if __name__ == "__main__":
    unittest.main()
