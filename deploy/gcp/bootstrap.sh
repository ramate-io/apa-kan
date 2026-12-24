#!/usr/bin/env bash
# One-time bootstrap for a NEW, approved Ododo project. Run from deploy/gcp.
set -euo pipefail
p=$(python -c 'from synth import project_for; import os; print(project_for(os.environ["ODODO_ENV"]))')
export CLOUDSDK_CORE_PROJECT="$p"
account=01DABB-9FD76A-6CB69C
gcloud projects create "$p" --name="Ododo $ODODO_ENV" --organization=97092360193
gcloud billing projects link "$p" --billing-account="$account"
gcloud services enable serviceusage.googleapis.com cloudresourcemanager.googleapis.com \
  billingbudgets.googleapis.com iam.googleapis.com artifactregistry.googleapis.com \
  cloudbuild.googleapis.com storage.googleapis.com logging.googleapis.com
number=$(gcloud projects describe "$p" --format='value(projectNumber)')
gcloud storage buckets create "gs://$p-state" --location=us-central1 \
  --uniform-bucket-level-access --public-access-prevention
gcloud storage buckets update "gs://$p-state" --versioning
gcloud services enable run.googleapis.com compute.googleapis.com sqladmin.googleapis.com \
  secretmanager.googleapis.com iap.googleapis.com dns.googleapis.com cloudquotas.googleapis.com
gcloud beta services identity create --service=iap.googleapis.com
gcloud billing budgets create --billing-account="$account" --billing-project="$number" \
  --display-name="Ododo $ODODO_ENV gross" --budget-amount=120USD \
  --filter-projects="projects/$number" --credit-types-treatment=exclude-all-credits \
  --threshold-rule=percent=0.5 --threshold-rule=percent=0.8 --threshold-rule=percent=1.0 \
  --threshold-rule=percent=1.0,basis=forecasted-spend
