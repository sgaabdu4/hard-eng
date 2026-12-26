import json
import pathlib
import unittest

from pictures import caption, size


class Pictures(unittest.TestCase):
    def test_wide_picture(self):
        self.assertEqual(size(2400, 1600), (1200, 800))

    def test_small_picture(self):
        self.assertEqual(size(640, 480), (640, 480))

    def test_caption(self):
        self.assertEqual(caption("Wren Abbot ", ""), "Picture: Wren Abbot")

    def test_kit_has_full_versions(self):
        self.assertTrue(all(v.count(".") == 2 for v in json.loads(pathlib.Path("kit.json").read_text()).values()))


if __name__ == "__main__":
    unittest.main()
