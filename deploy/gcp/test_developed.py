import unittest
from unittest.mock import Mock, patch
import rollout
from rollout import ACCESS_V1, DEVELOPED, OWNED, RANKED, ORDER, deploy_selection, image, select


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

    def test_ranked_requires_full_upgrade_and_keeps_the_clock_reader(self):
        new = dict(self.new, compatibility=RANKED)
        for baseline in (ACCESS_V1, DEVELOPED, OWNED):
            old = dict(self.old, compatibility=baseline)
            with self.assertRaises(ValueError):
                select(old, new, "all", 0)
            for service in ORDER:
                with self.assertRaises(ValueError):
                    select(old, new, service, 0, developed=True)
            upgraded, _ = select(old, new, "all", 0, developed=True)
            self.assertEqual(upgraded["compatibility"], RANKED)
            for service in (*ORDER, "all"):
                with self.assertRaises(ValueError):
                    select(upgraded, old, service, 0)
            with self.assertRaises(ValueError):
                select(old, dict(new, compatibility=dict(RANKED, ranked=2)), "all", 0, developed=True)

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

    @patch.dict("os.environ", ODODO_ENV="staging", ODODO_CUTOVER="developed",
                GITHUB_EVENT_NAME="workflow_dispatch")
    @patch("rollout.activate_access")
    @patch("rollout.command")
    @patch("rollout.build")
    @patch("rollout.Archive")
    def test_repeat_review(self, archive, build, command, activate):
        current = release("staging", RANKED, "1")
        source = release("staging", RANKED, "2")
        records = archive.return_value.refresh.return_value
        records.current.return_value = current
        records.floor.return_value = 0
        records.names = set()
        build.return_value = source
        sha = source["sha"]
        command.return_value = sha
        args = ["rollout.py", "staging", "stage", sha, "all"]
        with patch("sys.argv", args[:-1] + ["web"]), self.assertRaisesRegex(ValueError, "complete"):
            rollout.main()
        with patch("sys.argv", args):
            command.return_value = current["sha"]
            with self.assertRaisesRegex(ValueError, "staging review"):
                rollout.main()
            activate.assert_not_called()
            command.return_value = sha
            rollout.main()
            activate.assert_called_once()
            self.assertTrue(activate.call_args.kwargs["developed"])
            name, saved = records.create.call_args.args
            self.assertEqual(name, "verified/" + sha + ".json")
            self.assertEqual(saved["delivery"]["transition"], "developed")
            records.names.add(name)
            records.get.return_value = source
            with self.assertRaisesRegex(ValueError, "Immutable"):
                rollout.main()
            records.current.return_value = records.get.return_value = saved
            with patch("rollout.verify") as verify:
                rollout.main()
                verify.assert_called_once()
            activate.assert_called_once()
