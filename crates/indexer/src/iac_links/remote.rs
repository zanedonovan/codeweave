//! Syntactic evidence for the known Atmos convention, never a state address.
/// Match the literal registry identity and the admitted conventional layout.
/// A similarly named module or an unrelated directory does not establish a
/// static navigation target. No network, evaluation or host paths are used.
pub(super) fn producer_directory(
    module_source: &str,
    consumer: &str,
    component: &str,
) -> Option<String> {
    let source = module_source
        .strip_prefix("registry.terraform.io/")
        .unwrap_or(module_source);
    if source != "cloudposse/stack-config/yaml//modules/remote-state"
        || !component.split('/').all(valid_component_part)
    {
        return None;
    }
    let root = component_root(consumer)?;
    Some(format!("{root}/{component}"))
}

fn valid_component_part(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

fn component_root(consumer: &str) -> Option<&str> {
    const PREFIX: &str = "components/terraform/";
    let start = if consumer.starts_with(PREFIX) {
        0
    } else {
        consumer.find("/components/terraform/")? + 1
    };
    let end = start + PREFIX.len();
    let rest = &consumer[end..];
    (!rest.is_empty() && !rest.contains("/components/terraform/") && !rest.starts_with(PREFIX))
        .then(|| &consumer[..end - 1])
}

#[cfg(test)]
mod tests {
    use super::*;
    const SDK: &str = "cloudposse/stack-config/yaml//modules/remote-state";
    #[test]
    fn exact_registry_identity_not_a_basename() {
        let run = |s| producer_directory(s, "components/terraform/eks", "net");
        assert_eq!(run(SDK).as_deref(), Some("components/terraform/net"));
        let qualified = format!("registry.terraform.io/{SDK}");
        assert_eq!(run(&qualified), run(SDK));
        for other in [
            "other/stack-config/yaml//modules/remote-state",
            "./remote-state",
            "cloudposse/stack-config/yaml//modules/remote-state?rev=x",
            "evil/registry.terraform.io/cloudposse/stack-config/yaml//modules/remote-state",
        ] {
            assert!(run(other).is_none());
        }
    }
    #[test]
    fn component_must_have_safe_nonempty_path_segments() {
        let run = |c| producer_directory(SDK, "mono/components/terraform/service", c);
        assert_eq!(
            run("data/vpc_1").unwrap(),
            "mono/components/terraform/data/vpc_1"
        );
        for bad in [
            "",
            "..",
            "/net",
            "net/../vpc",
            "net/",
            "net//vpc",
            "net\\vpc",
            "key:state",
        ] {
            assert!(run(bad).is_none());
        }
    }
    #[test]
    fn scope_is_a_whole_conventional_checkout_directory() {
        let run = |d| producer_directory(SDK, d, "vpc");
        assert_eq!(
            run("mono/components/terraform/eks/api").unwrap(),
            "mono/components/terraform/vpc"
        );
        for bad in [
            "mono/other/eks",
            "mono/xcomponents/terraform/x",
            "mono/components/terraform/",
            "components/terraform/alpha/components/terraform/eks",
            "components/terraform/components/terraform/eks",
        ] {
            assert!(run(bad).is_none());
        }
    }
}
