mod health;
mod records;
mod server;

pub(crate) use server::run;

use std::sync::Arc;

use gandi_v5_livedns_api::Api;
use tokio::signal;

use crate::{
    config::AppConfig,
    generated::{
        AdjustRecordsResponse, Changes, Endpoint, Endpoints, Filters, GetRecordsResponse,
        InitializationApi, ListingApi, NegotiateResponse, SetRecordsResponse, UpdateApi,
    },
};

#[derive(Clone)]
struct Service {
    config: Arc<AppConfig>,
    api: Api,
}

#[async_trait::async_trait]
impl InitializationApi for Service {
    async fn negotiate(&self) -> NegotiateResponse {
        NegotiateResponse::Ok(Filters {
            filters: Some(self.config.filters.clone()),
        })
    }
}

#[async_trait::async_trait]
impl ListingApi for Service {
    async fn get_records(&self) -> GetRecordsResponse {
        let mut records: Vec<Endpoint> = vec![];

        for fqdn in self.config.filters.iter() {
            if let Ok(fqdn_records) = self.api.records(fqdn).await {
                for record in fqdn_records {
                    let targets =
                        records::external_dns_targets(&record.rrset_type, record.rrset_values);
                    records.push(Endpoint {
                        dns_name: Some(format!("{}.{}", record.rrset_name, fqdn)),
                        labels: None,
                        provider_specific: None,
                        record_ttl: record.rrset_ttl.map(|ttl| ttl.into()),
                        record_type: Some(record.rrset_type),
                        set_identifier: None,
                        targets: Some(targets),
                    });
                }
            } else {
                return GetRecordsResponse::InternalServerError;
            }
        }

        GetRecordsResponse::Ok(records)
    }
}

#[async_trait::async_trait]
impl UpdateApi for Service {
    async fn adjust_records(&self, body: Endpoints) -> AdjustRecordsResponse {
        AdjustRecordsResponse::Ok(body)
    }

    async fn set_records(&self, body: Changes) -> SetRecordsResponse {
        if let Some(records_to_delete) = body.delete {
            for record in records_to_delete {
                if self.delete_record(record).await.is_err() {
                    return SetRecordsResponse::InternalServerError;
                }
            }
        }

        if let Some(records_to_create) = body.create {
            for record in records_to_create {
                if self.create_record(record).await.is_err() {
                    return SetRecordsResponse::InternalServerError;
                }
            }
        }

        if let Some(records_to_update) = body.update_new {
            for record in records_to_update {
                if self.update_record(record).await.is_err() {
                    return SetRecordsResponse::InternalServerError;
                }
            }
        }

        SetRecordsResponse::NoContent
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
