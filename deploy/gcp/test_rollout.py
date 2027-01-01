import copy
import json
import unittest
from unittest.mock import Mock, patch

from rollout import Archive, COMPAT, LEGACY, ORDER, ROOT, rollout, select


class Releases(unittest.TestCase):
    def setUp(self):
        self.live = json.loads((ROOT / "releases/production.json").read_text())
        self.next = json.loads((ROOT / "releases/staging.json").read_text())
        # The draft-reader migration was a v1 -> v1 transition.
        self.next.update(compatibility=dict(LEGACY, bench_draft=COMPAT["bench_draft"], admin_access=0), images={k: "sha256:"+"f"*64 for k in ORDER})
        self.target, _ = select(self.live, self.next, "all", 0)

    def test_no_return_to_raw_key_panel(self):
        old = self.target
        live, _ = select(old, dict(self.next, browser_signer=1), "all", 0)
        for selection in ("admin", "all"):
            with self.assertRaisesRegex(ValueError, "server-side signing"):
                select(live, old, selection, 0)
        self.assertEqual(select(live, old, "web", 0)[0]["browser_signer"], 1)

    def test_select(self):
        client = dict(self.next)
        client.pop("compatibility")
        result, keys = select(self.live, client, "web", 0)
        self.assertEqual(keys, ("web",))
        self.assertEqual(result["images"]["server"], self.live["images"]["server"])
        self.assertEqual(result["admin_account"], self.live["admin_account"])
        self.assertNotIn("compatibility", result)
        self.assertEqual(self.target["compatibility"], self.next["compatibility"])

    def test_account_rules_require_explicit_transition(self):
        account = dict(COMPAT, rules=2, projection=1)
        candidate = dict(self.next, compatibility=account)
        with self.assertRaisesRegex(ValueError, "Explicit rules transition required"):
            select(self.live, candidate, "all", 0)
        upgraded = dict(self.live, compatibility=account)
        self.assertEqual(select(upgraded, candidate, "all", 0)[0]["compatibility"], account)
        with self.assertRaisesRegex(ValueError, "Explicit rules transition required"):
            select(upgraded, dict(candidate, compatibility=COMPAT), "all", 0)

    def test_developed_requires_explicit_transition(self):
        source = dict(self.next, compatibility=COMPAT)
        for service in ("web", "server", "all"):
            with self.assertRaisesRegex(ValueError, "Explicit rules transition required"):
                select(self.target, source, service, 0)
        # After a transition, the new reader must never be downgraded.
        current = dict(self.target, compatibility=COMPAT)
        with self.assertRaisesRegex(ValueError, "Explicit rules transition required"):
            select(current, self.next, "all", 0)
        result, _ = select(current, source, "all", 0)
        self.assertEqual(result["compatibility"], COMPAT)

    def test_j7_needs_all_services_and_keeps_new_readers(self):
        from rollout import PACKS, J7
        self.assertEqual(COMPAT, J7)
        old = dict(self.live, compatibility=PACKS)
        source = dict(self.next, compatibility=COMPAT, sources={})
        with self.assertRaisesRegex(ValueError, "Explicit rules transition"):
            select(old, source, "all", 0)
        for service in ORDER:
            with self.assertRaisesRegex(ValueError, "complete"):
                select(old, source, service, 0, developed=True)
        upgraded, _ = select(old, source, "all", 0, developed=True)
        self.assertEqual(upgraded["compatibility"], J7)
        for service in (*ORDER, "all"):
            with self.assertRaisesRegex(ValueError, "Explicit rules transition"):
                select(upgraded, old, service, 0)

    def test_pack_draw_reader_is_a_one_way_coordinated_release(self):
        from rollout import RANKED, PACKS
        old = dict(self.live, compatibility=RANKED)
        source = dict(self.next, compatibility=PACKS, sources={})
        for service in ORDER:
            with self.assertRaisesRegex(ValueError, "together"):
                select(old, source, service, 0)
        upgraded, _ = select(old, source, "all", 0)
        for service in (*ORDER, "all"):
            with self.assertRaisesRegex(ValueError, "downgrade"):
                select(upgraded, old, service, 0)
            select(upgraded, source, service, 0)
        mixed = dict(source, sources={"web": {"sha": "a" * 40}})
        with self.assertRaisesRegex(ValueError, "together"):
            select(old, mixed, "all", 0)

    def test_access_requires_paired_upgrade_and_blocks_old_reader(self):
        target = dict(self.next, compatibility=dict(self.next["compatibility"], admin_access=1))
        for service in ("admin", "server"):
            with self.assertRaisesRegex(ValueError, "together"):
                select(self.target, target, service, 0)
        upgraded, _ = select(self.target, target, "all", 0)
        for service in ("admin", "server", "all"):
            with self.assertRaisesRegex(ValueError, "downgrade"):
                select(upgraded, self.next, service, 0)
        self.assertEqual(select(upgraded, self.next, "web", 0)[0]["compatibility"]["admin_access"], 1)
        with self.assertRaisesRegex(ValueError, "projection"):
            select(upgraded, dict(target, compatibility=dict(target["compatibility"], projection=4)), "all", 0)

    @patch("rollout.verify")
    def test_interrupted_access_upgrade_resumes_forward(self, verify):
        from rollout import deploy_selection, image
        run, archive = Mock(env="production"), Mock(names=set())
        run.public_operator.return_value = "1" * 64
        source = dict(self.next, compatibility=dict(self.next["compatibility"], admin_access=1),
                      images={k: "sha256:" + "a"*64 for k in ORDER})
        target, keys = select(self.target, source, "all", 0)
        live = dict(self.target["images"])
        run.live_image.side_effect = lambda k: ("old-" + k, image(run.env, k, live[k]))
        run.serving.side_effect = lambda k, _: "old-" + k
        run.prepare.side_effect = lambda k, _: "new-" + k

        def route(k, revision):
            self.assertEqual(revision, "new-" + k)
            if k == "admin" and run.route.call_count == 2:
                raise RuntimeError("interruption")
            live[k] = target["images"][k]

        run.route.side_effect = route
        run.migrate.side_effect = [None, ValueError("legacy administrator")]
        with self.assertRaisesRegex(ValueError, "legacy administrator"):
            deploy_selection(run, archive, self.target, target, keys)
        run.prepare.assert_not_called()
        run.route.assert_not_called()
        archive.create.assert_not_called()
        run.migrate.side_effect = None
        with self.assertRaisesRegex(RuntimeError, "interruption"):
            deploy_selection(run, archive, self.target, target, keys)
        archive.record.assert_not_called()
        key, pending = archive.create.call_args.args
        archive.names.add(key)
        archive.get.return_value = pending
        self.assertEqual(live["server"], target["images"]["server"])
        self.assertEqual(run.migrate.call_args.args[1:], ("access-check", self.target["admin_account"], "1"*64))
        run.public_operator.return_value = "2"*64
        with self.assertRaisesRegex(ValueError, "Operator changed"):
            deploy_selection(run, archive, self.target, target, keys)
        run.public_operator.return_value = "1"*64
        verify.side_effect = RuntimeError("hosted probe failed")
        with self.assertRaisesRegex(RuntimeError, "hosted probe"):
            deploy_selection(run, archive, self.target, target, keys)
        self.assertEqual(live, target["images"])
        archive.record.assert_not_called()
        verify.side_effect = None
        deploy_selection(run, archive, self.target, target, keys)
        self.assertEqual([c.args[0] for c in run.route.call_args_list], ["server","admin","admin","web"])
        archive.record.assert_called_once_with(target)
        self.assertEqual(run.migrate.call_args.args[1], "post")

    def test_access_config(self):
        from rollout import Run
        run = Run("staging")
        owner = "a" * 64
        env = {"APA_KAN_ADMIN_ACCOUNT": owner, "APA_KAN_ALLOW_FIRST_ADMIN": "0",
               "APAKAN_CHAIN_ID": "ododo-staging-v1"}
        def describe(*args):
            values = [dict(name=k, value=v) for k, v in env.items()]
            return json.dumps(dict(spec=dict(template=dict(spec=dict(containers=[dict(env=values)])))))
        with patch.object(run, "cloud", side_effect=describe):
            run.check_access_config(owner)
            for name in env:
                with patch.dict(env, {name: "wrong"}), self.assertRaises(ValueError):
                    run.check_access_config(owner)

    def test_invalid(self):
        with self.assertRaises(ValueError):
            select(self.live, self.next, "web", 1)
        for field in ("api", "rules", "transaction"):
            source = copy.deepcopy(self.next)
            source["compatibility"][field] = "unsupported"
            with self.assertRaises(ValueError):
                select(self.live, source, "server", 0)
        self.next["images"]["web"] = "latest"
        with self.assertRaises(ValueError):
            select(self.live, self.next, "web", 0)

    def test_append_only_history(self):
        store = Archive("production")
        store.names = {"history/000-0.json", "history/005-1.json", "floor/2/a", "floor/1/b"}
        store.get = Mock()
        store.current()
        store.get.assert_called_once_with("history/005-1.json")
        self.assertEqual(store.floor(), 2)

    @patch("rollout.verify")
    def test_sequence(self, verify):
        release = Mock()
        release.attach_mock(verify, "verify")
        rollout(release.run, release.archive, self.live, self.target, ORDER)
        self.assertEqual([c[0] for c in release.mock_calls], [
            "run.serving"] * 3 + ["run.migrate"] + ["run.prepare", "run.serving"] * 3 +
            ["run.route"] * 3 + ["verify", "run.migrate", "archive.record"])
        self.assertEqual([c.args[1] for c in release.run.migrate.call_args_list], ["pre", "post"])

    @patch("rollout.verify", side_effect=RuntimeError("failed hosted game"))
    def test_restore(self, verify):
        run, store = Mock(), Mock()
        run.serving.side_effect = lambda k, _: "old-" + k
        run.prepare.side_effect = lambda k, _: "new-" + k
        with self.assertRaises(RuntimeError):
            rollout(run, store, self.live, self.target, ORDER)
        self.assertEqual([c.args[1] for c in run.route.call_args_list],
                         ["new-" + k for k in ORDER] + ["old-" + k for k in reversed(ORDER)])
        run.migrate.assert_called_once_with(self.target, "pre")
        store.record.assert_not_called()

    @patch("rollout.verify")
    def test_failed_pre_stops_traffic(self, verify):
        run, store = Mock(), Mock()
        run.migrate.side_effect = RuntimeError("lock busy")
        with self.assertRaises(RuntimeError):
            rollout(run, store, self.live, self.target, ORDER)
        run.prepare.assert_not_called()
        run.route.assert_not_called()
        store.record.assert_not_called()

    @patch("rollout.verify")
    def test_rollback_does_not_change_schema(self, verify):
        run, store = Mock(), Mock()
        rollout(run, store, self.target, self.live, ORDER, rollback=True)
        run.migrate.assert_not_called()
        store.record.assert_called_once_with(self.live)

    @patch("rollout.verify")
    def test_post_failure_restores_traffic(self, verify):
        run, store = Mock(), Mock()
        run.migrate.side_effect = [None, RuntimeError("audit failed")]
        run.serving.return_value = "old"
        with self.assertRaises(RuntimeError):
            rollout(run, store, self.live, self.target, ("server",))
        verify.assert_called_once_with(self.target)
        self.assertEqual(run.route.call_args.args, ("server", "old"))
        store.record.assert_not_called()

    @patch("rollout.verify")
    def test_changed_traffic_blocks_cutover(self, verify):
        run, store = Mock(), Mock()
        run.serving.side_effect = ["web", "api", "admin", "changed"]
        with self.assertRaisesRegex(ValueError, "Traffic changed"):
            rollout(run, store, self.live, self.target, ("web",))
        run.route.assert_not_called()
        run.migrate.assert_not_called()
        store.record.assert_not_called()

    @patch("rollout.command")
    def test_manifest_write_is_create_only(self, command):
        store = Archive("production")
        store.create("history/001-1.json", self.live)
        self.assertIn("--if-generation-match=0", command.call_args.args)
        self.assertIn("gs://ododo-production-970923-releases/history/001-1.json", command.call_args.args)

    def test_candidate_must_actually_start(self):
        from rollout import Run, image
        run = Run("staging")
        digest = self.next["images"]["server"]
        status = dict(latestCreatedRevisionName="new", latestReadyRevisionName="old",
                      traffic=[dict(tag="ododo-candidate", revisionName="new"), dict(percent=100, revisionName="old")])
        revision = dict(spec=dict(containers=[dict(image=image("staging", "server", digest))]),
                        status=dict(conditions=[dict(type="Ready", status="True", reason="Retired")]))
        with patch.object(run, "service", return_value=status), patch.object(run, "cloud") as cloud:
            cloud.return_value = json.dumps(revision)
            with self.assertRaisesRegex(ValueError, "startup probe"):
                run.prepare("server", digest)
            revision["status"]["conditions"].append(dict(type="ContainerHealthy", status="True"))
            cloud.return_value = json.dumps(revision)
            self.assertEqual(run.prepare("server", digest), "new")
            self.assertIn("--tag=ododo-candidate", cloud.call_args_list[0].args)

    @patch("rollout.rollout")
    def test_upgrade_reader_before_new_draft_writes(self, rollout):
        from rollout import deploy_selection
        archive = Mock()
        archive.floor.return_value = 0
        self.target["delivery"] = dict(operation="stage")
        deploy_selection(Mock(), archive, self.live, self.target, ORDER)
        reader = rollout.call_args_list[0].args[3]
        self.assertEqual(reader["images"]["server"], self.target["images"]["server"])
        self.assertEqual(reader["images"]["web"], self.live["images"]["web"])
        self.assertEqual(rollout.call_args_list[1].args[2], reader)
        self.assertEqual(rollout.call_args_list[1].args[4], ("admin", "web"))
        with self.assertRaisesRegex(ValueError, "bench format"):
            select(self.target, self.live, "all", 0)
        with self.assertRaisesRegex(ValueError, "Upgrade the server"):
            select(self.live, self.target, "web", 0)
