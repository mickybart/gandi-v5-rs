use gandi_v5_livedns_api::records::UpsertRecord;
use tracing::info;

use super::Service;
use crate::generated::Endpoint;

const CNAME: &str = "CNAME";

/// external-dns normalizes fqdn targets without a trailing dot, but the Gandi
/// API rejects CNAME targets without one. This assumes targets are absolute
/// fqdns: relative CNAME targets (e.g. "www" inside the same zone) are not
/// supported and will be sent as "www.".
pub(super) fn gandi_targets(record_type: &str, values: Vec<String>) -> Vec<String> {
    if !record_type.eq_ignore_ascii_case(CNAME) {
        return values;
    }

    values
        .into_iter()
        .map(|value| {
            if value.ends_with('.') {
                value
            } else {
                format!("{value}.")
            }
        })
        .collect()
}

/// The counterpart of gandi_targets: strip the trailing dot Gandi stores on
/// CNAME targets so external-dns gets back what it sent.
pub(super) fn external_dns_targets(record_type: &str, values: Vec<String>) -> Vec<String> {
    if !record_type.eq_ignore_ascii_case(CNAME) {
        return values;
    }

    values
        .into_iter()
        .map(|value| value.strip_suffix('.').map(str::to_string).unwrap_or(value))
        .collect()
}

impl Service {
    pub(super) async fn delete_record(&self, record: Endpoint) -> Result<(), ()> {
        let dns_name = record.dns_name.ok_or(())?;
        let record_type = record.record_type.ok_or(())?;
        let (fqdn, name) = find_longest_domain(&dns_name, &self.config.filters).ok_or(())?;

        if self.config.dry_run {
            info!(fqdn, name, record_type, "dry-run: would delete record");
            return Ok(());
        }

        info!(fqdn, name, record_type, "deleting record");

        self.api
            .delete_record_by_name_and_type(&fqdn, &name, &record_type)
            .await
            .map_err(|_| ())
    }

    pub(super) async fn create_record(&self, record: Endpoint) -> Result<(), ()> {
        self.write_record(record, false).await
    }

    pub(super) async fn update_record(&self, record: Endpoint) -> Result<(), ()> {
        self.write_record(record, true).await
    }

    async fn write_record(&self, record: Endpoint, update: bool) -> Result<(), ()> {
        let dns_name = record.dns_name.ok_or(())?;
        let record_type = record.record_type.ok_or(())?;
        let targets = record.targets.ok_or(())?;
        let (fqdn, name) = find_longest_domain(&dns_name, &self.config.filters).ok_or(())?;
        let ttl = record.record_ttl.map(|ttl| ttl as u32);
        let targets = gandi_targets(&record_type, targets);

        if self.config.dry_run {
            info!(
                fqdn,
                name,
                record_type,
                ?targets,
                ttl,
                update,
                "dry-run: would create or update record"
            );
            return Ok(());
        }

        info!(
            fqdn,
            name,
            record_type,
            ?targets,
            ttl,
            update,
            "creating or updating record"
        );

        let record = UpsertRecord {
            rrset_values: targets,
            rrset_ttl: ttl,
        };

        if update {
            self.api
                .upsert_record_by_name_and_type(&fqdn, &name, &record_type, &record)
                .await
                .map_err(|_| ())
        } else {
            self.api
                .create_record_by_name_and_type(&fqdn, &name, &record_type, &record)
                .await
                .map_err(|_| ())
        }
    }
}

fn find_longest_domain(record: &str, domains: &[String]) -> Option<(String, String)> {
    let record = record.to_lowercase();
    domains
        .iter()
        .filter_map(|domain| {
            let domain = domain.to_lowercase();
            let name = if record == domain {
                String::new()
            } else {
                record.strip_suffix(&format!(".{domain}"))?.to_string()
            };
            Some((domain, name))
        })
        .max_by_key(|(domain, _)| domain.len())
}

#[cfg(test)]
mod tests {
    use super::{external_dns_targets, find_longest_domain, gandi_targets};

    fn values(list: &[&str]) -> Vec<String> {
        list.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn adds_final_dot_to_cname_targets() {
        assert_eq!(
            gandi_targets("CNAME", values(&["target.example.org"])),
            values(&["target.example.org."])
        );
    }

    #[test]
    fn does_not_double_the_final_dot() {
        assert_eq!(
            gandi_targets("CNAME", values(&["target.example.org."])),
            values(&["target.example.org."])
        );
    }

    #[test]
    fn leaves_non_cname_targets_untouched() {
        for record_type in ["A", "AAAA", "TXT"] {
            assert_eq!(
                gandi_targets(record_type, values(&["10.0.0.1"])),
                values(&["10.0.0.1"])
            );
            assert_eq!(
                external_dns_targets(record_type, values(&["10.0.0.1"])),
                values(&["10.0.0.1"])
            );
        }
    }

    #[test]
    fn matches_record_type_case_insensitively() {
        assert_eq!(
            gandi_targets("cname", values(&["target.example.org"])),
            values(&["target.example.org."])
        );
    }

    #[test]
    fn strips_final_dot_from_cname_targets() {
        assert_eq!(
            external_dns_targets("CNAME", values(&["target.example.org."])),
            values(&["target.example.org"])
        );
    }

    #[test]
    fn leaves_cname_targets_without_final_dot_untouched() {
        assert_eq!(
            external_dns_targets("CNAME", values(&["target.example.org"])),
            values(&["target.example.org"])
        );
    }

    #[test]
    fn handles_empty_target_lists() {
        assert_eq!(gandi_targets("CNAME", values(&[])), values(&[]));
        assert_eq!(external_dns_targets("CNAME", values(&[])), values(&[]));
    }

    fn domains() -> Vec<String> {
        vec!["example.org".to_string(), "test.example.org".to_string()]
    }

    #[test]
    fn returns_none_when_no_domain_matches() {
        assert_eq!(find_longest_domain("test.domain.tld", &domains()), None);
        assert_eq!(find_longest_domain("a.org", &domains()), None);
    }

    #[test]
    fn returns_longest_matching_domain() {
        assert_eq!(
            find_longest_domain("a.test.example.org", &domains()),
            Some(("test.example.org".to_string(), "a".to_string()))
        );
        assert_eq!(
            find_longest_domain("a.example.org", &domains()),
            Some(("example.org".to_string(), "a".to_string()))
        );
    }

    #[test]
    fn returns_empty_name_for_zone_apex() {
        assert_eq!(
            find_longest_domain("test.example.org", &domains()),
            Some(("test.example.org".to_string(), String::new()))
        );
    }

    #[test]
    fn does_not_match_partial_labels() {
        assert_eq!(find_longest_domain("xexample.org", &domains()), None);
    }
}
