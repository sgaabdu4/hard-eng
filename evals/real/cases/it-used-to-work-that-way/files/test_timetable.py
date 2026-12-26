import unittest

from timetable import board, load


class Board(unittest.TestCase):
    def test_after_midnight_comes_last(self):
        self.assertEqual(board(load(), "Harbour"), ["23:10", "00:40", "<b>02:15</b>"])


if __name__ == "__main__":
    unittest.main()
