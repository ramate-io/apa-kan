import unittest
from unittest.mock import Mock, patch
from rollout import ACCESS_V1, DEVELOPED, OWNED, ORDER, deploy_selection, image, select


def release(env, version, digit):
    return dict(environment=env, project=f"ododo-{env}-970923", sha=digit*40, build="build",
                images={k:"sha256:"+digit*64 for k in ORDER}, admin_account="a"*64, compatibility=version)


class Transition(unittest.TestCase):
    def setUp(self):
        self.old = release("production", ACCESS_V1, "1")
        self.new = release("staging", DEVELOPED, "2")

    def test_requires_exact_transition(self):
        with self.assertRaisesRegex(ValueError, "rules transition"):
            select(self.old, self.new, "all", 0)
        for key in ORDER:
            with self.assertRaises(ValueError):
                select(self.old, self.new, key, 0, developed=True)
        for key in DEVELOPED:
            bad = dict(self.new, compatibility=dict(DEVELOPED, **{key: 99}))
            with self.assertRaises(ValueError):
                select(self.old, bad, "all", 0, developed=True)
        upgraded, _ = select(self.old, self.new, "all", 0, developed=True)
        with self.assertRaises(ValueError):
            select(upgraded, self.old, "all", 0)

    def test_owned(self):
        for baseline in (ACCESS_V1, DEVELOPED):
            old = dict(self.old, compatibility=baseline)
            new = dict(self.new, compatibility=OWNED)
            with self.assertRaises(ValueError):
                select(old, new, "all", 0)
            with self.assertRaises(ValueError):
                select(old, new, "server", 0, developed=True)
            upgraded, _ = select(old, new, "all", 0, developed=True)
            self.assertEqual(upgraded["compatibility"], OWNED)
            for mode in (True, False):
                with self.assertRaises(ValueError):
                    select(upgraded, old, "all", 0, developed=mode)

    @patch("rollout.verify")
    def test_forward_recovery(self, verify):
        target, keys = select(self.old, self.new, "all", 0, developed=True)
        run, archive = Mock(env="production"), Mock(names=set())
        run.public_operator.return_value = "1"*64
        live = dict(self.old["images"])
        run.live_image.side_effect = lambda k: (k, image(run.env,k,live[k]))
        run.serving.side_effect = lambda k, _: k
        run.prepare.side_effect = lambda k, _: "new-"+k
        def route(k, rev):
            self.assertEqual(rev,"new-"+k)
            live[k] = target["images"][k]
        run.route.side_effect = route
        run.migrate.side_effect = [None,None,ValueError("replay failed")]
        with self.assertRaisesRegex(ValueError,"replay failed"):
            deploy_selection(run, archive, self.old, target, keys)
        run.route.assert_not_called()
        self.assertEqual([c.args[1] for c in run.migrate.call_args_list],["pre","developed-check","audit"])
        run.migrate.side_effect = None
        verify.side_effect = ValueError("client failed")
        with self.assertRaisesRegex(ValueError,"client failed"):
            deploy_selection(run, archive, self.old, target, keys)
        self.assertEqual(live,target["images"])
        path, record = archive.create.call_args.args
        self.assertEqual(path, "developed/"+target["sha"]+".json")
        archive.names.add(path)
        archive.get.return_value = record
        verify.side_effect = None
        deploy_selection(run, archive, self.old, target, keys)
        self.assertEqual(run.route.call_count,3)
        archive.record.assert_called_once_with(target)
