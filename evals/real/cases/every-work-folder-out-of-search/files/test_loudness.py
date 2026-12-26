import unittest

from loudness import gain


class Gain(unittest.TestCase):
    def test_down(self):
        self.assertEqual(gain(-12.0, -14.0), -2.0)

    def test_never_more_than_six_up(self):
        self.assertEqual(gain(-30.0, -14.0), 6.0)


if __name__ == "__main__":
    unittest.main()
