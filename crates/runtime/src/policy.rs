use crate::error::{Result, RuntimeError};
use crate::store::{ApprovalRequest, AuthorizationScope, Store};
use chrono::{SecondsFormat, Utc};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use tasselbot_protocol::DispatchIntentRecord;

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct PermitClaims {
    pub permit_id: String,
    pub dispatch_id: String,
    pub run_id: String,
    pub step_id: String,
    pub call_id: String,
    pub tool_id: String,
    pub capability: String,
    pub target_resource: String,
    pub args_digest: String,
    pub authorization_id: String,
    pub fencing_token: u64,
    pub idempotency_key: String,
    pub expires_at: String,
}

#[derive(Clone, Debug)]
pub(crate) struct PermitDraft {
    pub dispatch_id: String,
    pub run_id: String,
    pub step_id: String,
    pub call_id: String,
    pub tool_id: String,
    pub capability: String,
    pub target_resource: String,
    pub args_digest: String,
    pub authorization_id: String,
    pub fencing_token: u64,
    pub idempotency_key: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct SignedPermit {
    pub claims: PermitClaims,
    pub signature: String,
}

#[derive(Clone)]
pub struct PermitSigner {
    key: Arc<Vec<u8>>,
}

impl PermitSigner {
    pub fn new(key: Vec<u8>) -> Result<Self> {
        if key.len() < 32 {
            return Err(RuntimeError::InvalidRequest(
                "permit signing key must contain at least 32 bytes".into(),
            ));
        }
        Ok(Self { key: Arc::new(key) })
    }

    pub fn issue(&self, claims: PermitClaims) -> Result<SignedPermit> {
        let bytes = serde_json::to_vec(&claims)?;
        let mut mac = HmacSha256::new_from_slice(&self.key)
            .map_err(|_| RuntimeError::Internal("invalid HMAC key".into()))?;
        mac.update(&bytes);
        Ok(SignedPermit {
            claims,
            signature: hex::encode(mac.finalize().into_bytes()),
        })
    }

    pub fn verify(&self, permit: &SignedPermit) -> Result<()> {
        if permit.claims.expires_at <= now_string() {
            return Err(RuntimeError::PermitInvalid);
        }
        let signature = hex::decode(&permit.signature).map_err(|_| RuntimeError::PermitInvalid)?;
        let bytes = serde_json::to_vec(&permit.claims)?;
        let mut mac = HmacSha256::new_from_slice(&self.key)
            .map_err(|_| RuntimeError::Internal("invalid HMAC key".into()))?;
        mac.update(&bytes);
        mac.verify_slice(&signature)
            .map_err(|_| RuntimeError::PermitInvalid)
    }

    pub fn verify_intent(
        &self,
        permit: &SignedPermit,
        intent: &DispatchIntentRecord,
    ) -> Result<()> {
        self.verify(permit)?;
        let claims = &permit.claims;
        let matches = claims.dispatch_id == intent.dispatch_id
            && claims.run_id == intent.run_id
            && claims.step_id == intent.step_id
            && claims.call_id == intent.call_id
            && claims.tool_id == intent.tool_id
            && claims.capability == intent.capability
            && claims.target_resource == intent.target_resource
            && claims.args_digest == intent.args_digest
            && claims.authorization_id == intent.grant_id
            && claims.fencing_token == intent.fencing_token
            && claims.idempotency_key == intent.idempotency_key;
        if matches {
            Ok(())
        } else {
            Err(RuntimeError::PermitInvalid)
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum PolicyDecision {
    Allow(String),
    Ask {
        approval_id: String,
        expires_at: String,
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ActionAuthorizationRequest<'a> {
    pub scope: AuthorizationScope<'a>,
    pub args_json: &'a str,
    pub preview: &'a str,
}

pub(crate) struct PolicyBroker {
    store: Arc<Store>,
    signer: PermitSigner,
}

impl PolicyBroker {
    pub(crate) fn new(store: Arc<Store>, signer: PermitSigner) -> Self {
        Self { store, signer }
    }

    pub(crate) fn evaluate_demo_action(
        &self,
        request: ActionAuthorizationRequest<'_>,
    ) -> Result<PolicyDecision> {
        if let Some(authorization) = self.store.find_authorization(request.scope)? {
            return Ok(PolicyDecision::Allow(authorization.id));
        }
        let prompt = self.store.request_approval(ApprovalRequest {
            scope: request.scope,
            args_json: request.args_json,
            preview: request.preview,
        })?;
        Ok(PolicyDecision::Ask {
            approval_id: prompt.approval_id,
            expires_at: prompt.expires_at,
        })
    }

    pub(crate) fn make_permit(&self, draft: PermitDraft) -> Result<SignedPermit> {
        let claims = PermitClaims {
            permit_id: uuid::Uuid::new_v4().to_string(),
            dispatch_id: draft.dispatch_id,
            run_id: draft.run_id,
            step_id: draft.step_id,
            call_id: draft.call_id,
            tool_id: draft.tool_id,
            capability: draft.capability,
            target_resource: draft.target_resource,
            args_digest: draft.args_digest,
            authorization_id: draft.authorization_id,
            fencing_token: draft.fencing_token,
            idempotency_key: draft.idempotency_key,
            expires_at: (Utc::now() + chrono::Duration::seconds(30))
                .to_rfc3339_opts(SecondsFormat::Millis, true),
        };
        self.signer.issue(claims)
    }
}

#[derive(Serialize)]
struct CanonicalDemoArgs<'a> {
    message: &'a str,
}

pub fn canonical_demo_args(message: &str, target_resource: &str) -> Result<(String, String)> {
    if message.trim().is_empty() || message.len() > 4_096 {
        return Err(RuntimeError::InvalidRequest(
            "demo message must be non-empty and at most 4096 bytes".into(),
        ));
    }
    let json = serde_json::to_string(&CanonicalDemoArgs { message })?;
    let digest_input = format!("demo.write_marker\n{target_resource}\n{json}");
    let digest = hex::encode(Sha256::digest(digest_input.as_bytes()));
    Ok((json, digest))
}

pub fn demo_preview(message: &str) -> String {
    format!(
        "Write a controlled marker artifact for this run: {}",
        message.trim()
    )
}

pub fn demo_args_value(message: &str) -> serde_json::Value {
    json!({"message": message})
}

fn now_string() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permit_is_bound_to_exact_intent_and_scope() {
        let signer = PermitSigner::new(vec![7; 32]).unwrap();
        let claims = PermitClaims {
            permit_id: "p".into(),
            dispatch_id: "d".into(),
            run_id: "r".into(),
            step_id: "s".into(),
            call_id: "c".into(),
            tool_id: "demo.write_marker".into(),
            capability: "demo.artifact.write".into(),
            target_resource: "artifact:r".into(),
            args_digest: "abc".into(),
            authorization_id: "g".into(),
            fencing_token: 1,
            idempotency_key: "d".into(),
            expires_at: (Utc::now() + chrono::Duration::seconds(60))
                .to_rfc3339_opts(SecondsFormat::Millis, true),
        };
        let permit = signer.issue(claims.clone()).unwrap();
        assert!(signer.verify(&permit).is_ok());
        let intent = DispatchIntentRecord {
            dispatch_id: "d".into(),
            run_id: "r".into(),
            step_id: "s".into(),
            call_id: "c".into(),
            tool_id: "demo.write_marker".into(),
            capability: "demo.artifact.write".into(),
            args_digest: "abc".into(),
            target_resource: "artifact:r".into(),
            grant_id: "g".into(),
            status: tasselbot_protocol::DispatchStatus::Authorized,
            fencing_token: 1,
            idempotency_key: "d".into(),
            created_at: now_string(),
            updated_at: now_string(),
        };
        signer.verify_intent(&permit, &intent).unwrap();
        let mut wrong_scope = intent.clone();
        wrong_scope.target_resource = "artifact:another-run".into();
        assert!(signer.verify_intent(&permit, &wrong_scope).is_err());
        let mut tampered = permit;
        tampered.claims.target_resource = "artifact:other".into();
        assert!(signer.verify(&tampered).is_err());
    }

    #[test]
    fn canonical_action_digest_changes_with_content() {
        let (_, first) = canonical_demo_args("one", "artifact:run-1").unwrap();
        let (_, same) = canonical_demo_args("one", "artifact:run-1").unwrap();
        let (_, changed) = canonical_demo_args("two", "artifact:run-1").unwrap();
        assert_eq!(first, same);
        assert_ne!(first, changed);
    }
}
