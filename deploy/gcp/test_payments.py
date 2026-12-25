import json
import unittest
from unittest.mock import patch
from payments import MAIL, MAIL_SECRETS, ENROLLMENT, configure_payments, mount, SECRETS


class StripeIsolation(unittest.TestCase):
    def test_policy(self):
        for env in ("production", "staging", "preview", "unknown"):
            project = "ododo-" + env + "-970923"
            entries = []
            def add(kind, key, **kwargs):
                entries.append((kind, key, kwargs))
            settings = {"APAKAN_CORS_ORIGINS": "https://example.org"}
            with patch.dict(MAIL, {env: (1, 2)}), patch.dict(ENROLLMENT, {env: (1, 2, 3, False)}):
                versions = configure_payments(add, env, project, "api", settings)
            if env in ("preview", "unknown"):
                self.assertFalse(entries or versions)
                continue
            self.assertEqual(settings["ODODO_PURCHASES"], "0")
            self.assertEqual(settings["ODODO_PAYMENT_MODE"], "live" if env == "production" else "sandbox")
            template, container, deps = {"volumes": []}, {"volume_mounts": []}, []
            mount(template, container, deps, versions)
            self.assertEqual(settings["ODODO_HOSTED_MAIL"], "resend")
            for key in SECRETS + MAIL_SECRETS:
                self.assertIn(f"ododo-{env}-{key}", json.dumps(template))
            for kind, _, cfg in entries:
                self.assertEqual(project, cfg["project"])
                if kind.endswith("_iam_member"):
                    self.assertEqual("api", cfg["member"])
                    self.assertEqual("roles/secretmanager.secretAccessor", cfg["role"])
            self.assertNotIn("latest", json.dumps(template))
