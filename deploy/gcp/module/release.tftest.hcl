mock_provider "google" {
  mock_resource "google_service_account" {
    defaults = {
      name  = "projects/mock-project/serviceAccounts/ododo@mock-project.iam.gserviceaccount.com"
      email = "ododo@mock-project.iam.gserviceaccount.com"
    }
  }
}
mock_provider "github" {}

run "preview" {
  command = plan
  assert {
    condition     = google_cloud_run_v2_service.admin.iap_enabled && google_cloud_run_v2_service.admin.default_uri_disabled
    error_message = "Keep the admin service behind IAP."
  }
  assert {
    condition     = google_storage_bucket.releases.public_access_prevention == "enforced"
    error_message = "Keep release history private."
  }
}
