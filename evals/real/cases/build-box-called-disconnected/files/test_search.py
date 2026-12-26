import unittest

from search import find, load


class Search(unittest.TestCase):
    def test_voices(self):
        self.assertEqual([p["title"] for p in find(load(), "SSA")], ["The Long Meadow"])

    def test_copies(self):
        self.assertEqual(len(find(load(), "SATB", 40)), 2)


if __name__ == "__main__":
    unittest.main()
