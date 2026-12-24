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
            self.assertTrue(admin["iap_enabled"] and admin["default_uri_disabled"])
            self.assertFalse(admin["invoker_iam_disabled"])
            grants = resources["google_secret_manager_secret_iam_member"]
            self.assertTrue(grants["admin-seed"]["member"].startswith("user:"))
            self.assertNotIn("admin-seed", json.dumps(resources["google_cloud_run_v2_service"]))
            release["project"] = "someone-else"
            with patch.object(module, "ROOT", temp), self.assertRaises(ValueError):
                synth(env, release)
