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
    condition     = !google_cloud_run_v2_service.admin.iap_enabled && google_cloud_run_v2_service.admin.invoker_iam_disabled && google_cloud_run_v2_service.admin.ingress == "INGRESS_TRAFFIC_INTERNAL_LOAD_BALANCER" && google_cloud_run_v2_service.admin.default_uri_disabled
    error_message = "Serve the signer login only through the HTTPS load balancer."
  }
  assert {
    condition     = google_storage_bucket.releases.public_access_prevention == "enforced"
    error_message = "Keep release history private."
  }
}
