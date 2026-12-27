import json
import unittest
import tempfile
from pathlib import Path
from unittest.mock import patch
from synth import project_for, synth, SERVICES


class IsolationTests(unittest.TestCase):
    def test_names(self):
        for name in [None, "", "Prod", "../production", "api", "admin", "abc-", "a" * 14]:
            with self.assertRaises(ValueError):
                project_for(name)

    def test_revision_names(self):
        from services import fresh_revisions
        kind = "google_cloud_run_v2_service"
        def service():
            return {"lifecycle": {"ignore_changes": [
                "template[0].revision", "template[0].containers[0].image", "traffic"]}}
        config = {"resource": {kind: {key: service() for key in SERVICES}}}
        changes = {"resource_changes": [
            dict(type=kind, name=key, change=dict(actions=["update"], before=dict(template=[1]),
                 after=dict(template=[2 if key == "server" else 1]))) for key in SERVICES]}
        self.assertEqual(fresh_revisions(config, changes), ["server"])
        for key, resource in config["resource"][kind].items():
            ignored = resource["lifecycle"]["ignore_changes"]
            self.assertEqual("template[0].revision" in ignored, key != "server")
            self.assertIn("template[0].containers[0].image", ignored)
            self.assertIn("traffic", ignored)

    def test_isolation(self):
        for env in ["staging", "production", "preview"]:
            project = project_for(env)
            release = dict(project=project, environment=env, admin_account="0"*64,
                           images={key: "sha256:"+"f"*64 for key in SERVICES})
            temporary = tempfile.TemporaryDirectory()
            self.addCleanup(temporary.cleanup)
            temp = Path(temporary.name)
            import synth as module
            for path in ("module", ".terraform.lock.hcl"):
                (temp / path).symlink_to(module.ROOT / path)
            with patch.object(module, "ROOT", temp):
                target = synth(env, release)
            config = json.loads((target / "cdk.tf.json").read_text())
            self.assertEqual(config["terraform"]["backend"]["gcs"],
                             dict(bucket=project+"-state", prefix="ododo/"+env))
            self.assertEqual(config["provider"]["google"]["project"], project)
            resources = config["resource"]
            admin = resources["google_cloud_run_v2_service"]["admin"]
            self.assertFalse(admin["iap_enabled"])
            self.assertTrue(admin["invoker_iam_disabled"] and admin["default_uri_disabled"])
            self.assertEqual(admin["ingress"], "INGRESS_TRAFFIC_INTERNAL_LOAD_BALANCER")
            self.assertNotIn("google_iap_web_cloud_run_service_iam_member", resources)
            self.assertNotIn("iap", resources.get("google_cloud_run_v2_service_iam_member", {}))
            grants = resources["google_secret_manager_secret_iam_member"]
            self.assertTrue(grants["admin-seed"]["member"].startswith("user:"))
            self.assertNotIn("admin-seed", json.dumps(resources["google_cloud_run_v2_service"]))
            release["project"] = "someone-else"
            with patch.object(module, "ROOT", temp), self.assertRaises(ValueError):
                synth(env, release)
            if env == "preview":
                self.assertNotIn("google_cloud_run_v2_job", resources)
                continue
            for service in resources["google_cloud_run_v2_service"].values():
                ignored = service["lifecycle"]["ignore_changes"]
                self.assertIn("template[0].revision", ignored)
                self.assertIn("template[0].containers[0].image", ignored)
                self.assertIn("traffic", ignored)
                self.assertNotIn("template", ignored)
            server = resources["google_cloud_run_v2_service"]["server"]["template"]
            volumes = [v["name"] for v in server["volumes"]]
            self.assertEqual(volumes[-1], "cloudsql")
            self.assertEqual(volumes, [v["name"] for v in server["containers"][0]["volume_mounts"]])
            job = resources["google_cloud_run_v2_job"]["migration"]
            self.assertNotIn("operator-seed", json.dumps(job))
            self.assertNotIn("admin-seed", json.dumps(job))
            self.assertIn("database-url", json.dumps(job))
            self.assertIn("google_service_account.migrate.email", json.dumps(job))
            wif = resources["google_iam_workload_identity_pool_provider"]["github"]
            for value in ("1414525119", "131487233", "ododo-" + env, "ododo.yml@refs/heads/main"):
                self.assertIn(value, wif["attribute_condition"])
            roles = json.dumps(resources["google_project_iam_custom_role"])
            self.assertNotIn("setIamPolicy", roles)
            self.assertNotIn("secretmanager", roles)
            self.assertEqual("cloudbuild.builds.create" in roles, env == "staging")
            if env == "staging":
                settings = resources["github_repository_environment"]["production"]
                self.assertTrue(settings["reviewers"])
                self.assertFalse(settings["can_admins_bypass"])
