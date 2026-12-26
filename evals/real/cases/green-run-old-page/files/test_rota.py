import unittest

from rota import table


class Rota(unittest.TestCase):
    def test_sorted_by_day(self):
        page = table([{"day": "2026-12-19", "guide": "Bea"}, {"day": "2026-12-18", "guide": "Olu"}])
        self.assertLess(page.index("Olu"), page.index("Bea"))

    def test_keys_column(self):
        page = table([{"day": "2026-12-18", "guide": "Olu", "room": "Clock room", "keys": "Bea"}])
        self.assertIn("<th>Keys</th>", page)
        self.assertIn("<td>Bea</td>", page)

    def test_no_keys_yet(self):
        self.assertIn("<td>-</td>", table([{"day": "2026-12-18", "guide": "Olu", "room": "Clock room"}]))


if __name__ == "__main__":
    unittest.main()
