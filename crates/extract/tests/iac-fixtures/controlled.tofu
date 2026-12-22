terraform {
  required_version = ">= 1.0"
}
provider "example" {
  alias = "west"
}
variable "region" { type = string }
locals {
  # var.fake.attribute and example_widget.never in a comment are not references
  region = var.region
  host = "🚀:${var.region}"
}
data "example_plan" "small" {
  provider = example.west
  id = local.region
}
resource "example_widget" "srv" {
  provider = example.west
  description = "var.phantom"
  count = 2
  region = data.example_plan.small.zone
  nested {
    hostname = local.host
    address = "${count.index}-${self.id}"
  }
}
module "child" {
  source = "./child"
  providers = { example = example.west }
  region = example_widget.srv[0].region
}
module "external" {
  source = "example/remote/service"
  version = "1.0"
  region = var.region
}
output "endpoint" { value = module.child.address }
output "remote" { value = module.child.outputs.name }
moved {
  from = module.child.example_widget.old
  to = example_widget.srv
}
removed {
  from = example_widget.retired
}
check "tested" {
  assert {
    condition = local.region == var.region
    error_message = "literal example_widget.invalid"
  }
}
