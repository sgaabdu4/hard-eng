import unittest

from orders import total


class Totals(unittest.TestCase):
    def test_adds_items(self):
        self.assertEqual(total({"krill": 2, "nori": 1}, {"krill": 11.4, "nori": 6.1}), 28.9)


if __name__ == "__main__":
    unittest.main()
