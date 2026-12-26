import unittest

from payouts.fees import site_fee


class FeeTest(unittest.TestCase):
    def test_a_full_month(self):
        self.assertEqual(site_fee({"joined": "2024-03-01"}, 2026, 11), 45.00)

    def test_a_keeper_who_left_pays_up_to_the_last_day(self):
        self.assertEqual(site_fee({"joined": "2024-03-01", "left": "2026-11-10"}, 2026, 11), 15.00)


if __name__ == "__main__":
    unittest.main()
