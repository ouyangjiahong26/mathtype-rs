"""Unit tests for the double-click takeover's click handling.

The handler is a UNO mouse-click handler; which clicks it claims is pure
logic and is tested here against injected collaborators. Real registration on
a controller is exercised in test_takeover_uno.py.
"""

import unittest

from mathtyper.takeover import Takeover


class FakeEvent:
    def __init__(self, x, y, click_count):
        self.X = x
        self.Y = y
        self.ClickCount = click_count


class TakeoverTests(unittest.TestCase):
    def setUp(self):
        self.hit = None
        self.edits = []
        self.takeover = Takeover(lambda x, y: self.hit, lambda obj: self.edits.append(obj))

    def test_the_second_click_of_a_double_click_on_an_equation_is_claimed(self):
        self.hit = "equation"
        self.assertFalse(self.takeover.mousePressed(FakeEvent(10, 20, 1)))
        self.assertTrue(self.takeover.mousePressed(FakeEvent(10, 20, 2)))
        self.assertEqual(self.edits, ["equation"])

    def test_the_release_that_ends_a_claimed_gesture_is_consumed_too(self):
        self.hit = "equation"
        self.takeover.mousePressed(FakeEvent(10, 20, 2))
        self.assertTrue(self.takeover.mouseReleased(FakeEvent(11, 19, 2)), "the host must not finish the gesture")
        self.assertFalse(self.takeover.mouseReleased(FakeEvent(11, 19, 2)), "only once")

    def test_a_double_click_elsewhere_passes_through(self):
        self.hit = None
        self.assertFalse(self.takeover.mousePressed(FakeEvent(10, 20, 2)))
        self.assertEqual(self.edits, [])

    def test_a_single_click_is_never_claimed(self):
        self.hit = "equation"
        self.assertFalse(self.takeover.mousePressed(FakeEvent(10, 20, 1)))
        self.assertEqual(self.edits, [], "the first click still selects the object in the host")

    def test_a_release_after_an_unclaimed_press_passes_through(self):
        self.assertFalse(self.takeover.mouseReleased(FakeEvent(10, 20, 2)))

    def test_a_drag_ending_far_from_the_press_is_not_swallowed(self):
        self.hit = "equation"
        self.takeover.mousePressed(FakeEvent(10, 20, 2))
        self.assertFalse(self.takeover.mouseReleased(FakeEvent(80, 90, 2)))


if __name__ == "__main__":
    unittest.main()
