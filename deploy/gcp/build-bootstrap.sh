#!/usr/bin/env bash
set -euo pipefail
p=ododo-staging-970923
sa=ododo-builder@$p.iam.gserviceaccount.com
region=us-central1
export CLOUDSDK_CORE_PROJECT="$p"
gcloud iam service-accounts create ododo-builder --display-name="Ododo image builder"
gcloud artifacts repositories create ododo --location="$region" --repository-format=docker --immutable-tags
gcloud artifacts repositories add-iam-policy-binding ododo --location="$region" --member="serviceAccount:$sa" --role=roles/artifactregistry.writer >/dev/null
gcloud projects add-iam-policy-binding "$p" --member="serviceAccount:$sa" --role=roles/logging.logWriter >/dev/null
gcloud storage buckets create "gs://$p-sources" --location="$region" --uniform-bucket-level-access --public-access-prevention
gcloud storage buckets add-iam-policy-binding "gs://$p-sources" --member="serviceAccount:$sa" --role=roles/storage.objectViewer >/dev/null
