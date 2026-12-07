"""Unit tests for handing work to LibreOffice's main loop thread.

The service that posts a callback is replaced by a recorder, so these pin the
glue without LibreOffice: which service is asked for, and that the action runs
when the posted callback is notified. The delivery itself is covered in
test_session_uno.py.
"""

import unittest
from types import SimpleNamespace

from mathtyper.mainloop import main_loop_deliver


class FakeAsyncCallback:
    """Stands in for com.sun.star.awt.AsyncCallback: keeps every posted callback."""

    def __init__(self):
        self.posted = []

    def addCallback(self, callback, data):  # noqa: N802 (UNO name)
        self.posted.append((callback, data))


class MainLoopDeliverTests(unittest.TestCase):
    def setUp(self):
        self.service = FakeAsyncCallback()
        created = []

        def create_instance(name, context):
            created.append(name)
            return self.service

        self.context = SimpleNamespace(
            ServiceManager=SimpleNamespace(createInstanceWithContext=create_instance))
        self.created = created

    def test_the_action_runs_when_the_posted_callback_is_notified(self):
        ran = []

        main_loop_deliver(self.context)(lambda: ran.append("ran"))
        self.assertEqual(ran, [], "the action waits for the main loop")

        [(callback, data)] = self.service.posted
        callback.notify(data)

        self.assertEqual(ran, ["ran"])

    def test_each_action_gets_a_callback_of_its_own(self):
        deliver = main_loop_deliver(self.context)
        deliver(lambda: None)
        deliver(lambda: None)

        self.assertEqual(len(self.service.posted), 2)
        self.assertIsNot(self.service.posted[0][0], self.service.posted[1][0])

    def test_the_callback_service_is_the_one_libreoffice_provides(self):
        main_loop_deliver(self.context)

        self.assertEqual(self.created, ["com.sun.star.awt.AsyncCallback"])


if __name__ == "__main__":
    unittest.main()
