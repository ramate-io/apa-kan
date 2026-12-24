terraform {
  required_version = ">= 1.11.0, < 2.0.0"
  required_providers {
    random = {
      source = "hashicorp/random"
      version = "3.7.2"
    }
    google = {
      source = "hashicorp/google"
      version = "8.12.0"
    }
  }
}
