//! The normalized view of a ledger: the facts a correct indexer must record,
//! in a stable JSON shape that `expected.json` files and the replay harness
//! compare against.
//!
//! Two rules shape it. Hashes are recomputed from the envelope and the
//! network passphrase, never trusted from elsewhere. Participants come from
//! the ledger entries the transaction actually changed (the meta), not from
//! the accounts named in the envelope.

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use stellar_xdr::{
    AccountId, Asset, ClaimAtom, Claimant, ContractEvent, ContractEventBody,
    CreateClaimableBalanceResult, FeeBumpTransactionInnerTx, GeneralizedTransactionSet,
    InnerTransactionResultResult, LedgerCloseMeta, LedgerEntry, LedgerEntryChange,
    LedgerEntryChanges, LedgerEntryData, LedgerEntryExt, LedgerHeaderHistoryEntry, LedgerKey,
    Limits, MuxedAccount, Operation, OperationBody, OperationResult, OperationResultTr,
    PathPaymentStrictReceiveResult, PathPaymentStrictSendResult, PublicKey, TransactionEnvelope,
    TransactionMeta, TransactionPhase, TransactionResultMeta, TransactionResultResult,
    TxSetComponent, WriteXdr,
};

/// The format version of the normalized output. Bump it when the shape changes.
pub const FORMAT_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Normalized {
    pub format: u32,
    pub ledgers: Vec<NormalizedLedger>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedLedger {
    pub sequence: u32,
    pub protocol: u32,
    pub close_time: u64,
    pub transactions: Vec<NormalizedTx>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedTx {
    /// Hash the network knows the transaction by: the fee-bump hash for a fee bump.
    pub hash: String,
    /// Hash of the inner transaction, only for a fee bump.
    pub inner_hash: Option<String>,
    /// Account that paid the fee, as a G... address.
    pub fee_source: String,
    pub fee_source_mux_id: Option<u64>,
    /// Source account of the (inner) transaction, as a G... address.
    pub source: String,
    pub source_mux_id: Option<u64>,
    pub fee_charged: i64,
    pub successful: bool,
    /// Result code, such as `TxSuccess` or `TxFeeBumpInnerSuccess`.
    pub result: String,
    /// Result code of the inner transaction, only for a fee bump.
    pub inner_result: Option<String>,
    pub operations: Vec<NormalizedOp>,
    pub events: Vec<NormalizedEvent>,
    /// G... addresses whose account or trustline entries this transaction
    /// changed, fee processing included. Sorted.
    pub participants: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedOp {
    pub index: usize,
    /// Operation type, such as `Payment`.
    #[serde(rename = "type")]
    pub kind: String,
    pub source: String,
    pub source_mux_id: Option<u64>,
    /// Receiving account for operations that have one (payments, path
    /// payments, create account, account merge), as a G... address.
    pub destination: Option<String>,
    pub destination_mux_id: Option<u64>,
    /// Operation type and result code, such as `PaymentSuccess`, or an outer
    /// code such as `OpNoAccount`. None when the
    /// transaction failed before its operations ran.
    pub result: Option<String>,
    /// For a successful path payment: what the destination actually received.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_received: Option<i64>,
    /// For a successful path payment: one trade per fill, in result order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trades: Vec<Trade>,
    /// For a successful create-claimable-balance: the new balance id, which
    /// only appears in the result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balance_id: Option<String>,
    /// For create-claimable-balance: every claimant, in envelope order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claimants: Vec<String>,
    /// Ledger entries this operation created whose reserve another account
    /// pays, taken from the meta.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sponsored: Vec<Sponsored>,
}

/// One fill of a path payment: against an order book offer or a liquidity pool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trade {
    /// `order_book` or `liquidity_pool`.
    pub kind: String,
    /// Offer owner, for an order book fill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seller: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer_id: Option<i64>,
    /// Pool id, for a liquidity pool fill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool: Option<String>,
    /// `native` or `CODE:ISSUER`. Sold and bought are from the seller's or
    /// pool's side.
    pub asset_sold: String,
    pub amount_sold: i64,
    pub asset_bought: String,
    pub amount_bought: i64,
}

/// A ledger entry created with a sponsor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sponsored {
    /// Entry type, such as `ClaimableBalance`.
    pub entry: String,
    pub sponsor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedEvent {
    /// Operation index for an operation-level event; None for a
    /// transaction-level event.
    pub operation: Option<usize>,
    /// For transaction-level events, the stage, such as `BeforeAllTxs`.
    pub stage: Option<String>,
    pub contract: Option<String>,
    /// `Contract`, `System` or `Diagnostic`.
    pub kind: String,
    /// Topics and data as base64 XDR `ScVal`s.
    pub topics: Vec<String>,
    pub data: String,
}

#[derive(Debug, thiserror::Error)]
pub enum NormalizeError {
    #[error("transaction {0} has no envelope in the ledger's transaction set")]
    MissingEnvelope(String),
    #[error("cannot hash an envelope: {0}")]
    Hash(stellar_xdr::Error),
    #[error("cannot encode an event value: {0}")]
    Encode(stellar_xdr::Error),
}

/// The network id: SHA-256 of the network passphrase.
pub fn network_id(passphrase: &str) -> [u8; 32] {
    Sha256::digest(passphrase.as_bytes()).into()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Normalize a sequence of ledgers from one network.
pub fn normalize(
    ledgers: &[LedgerCloseMeta],
    passphrase: &str,
) -> Result<Normalized, NormalizeError> {
    let id = network_id(passphrase);
    let ledgers = ledgers
        .iter()
        .map(|l| normalize_ledger(l, id))
        .collect::<Result<_, _>>()?;
    Ok(Normalized {
        format: FORMAT_VERSION,
        ledgers,
    })
}

/// A transaction's result and meta, the same for every meta version.
struct Processed<'a> {
    hash: [u8; 32],
    result: &'a stellar_xdr::TransactionResult,
    fee_processing: &'a LedgerEntryChanges,
    apply: &'a TransactionMeta,
    post_apply_fee: Option<&'a LedgerEntryChanges>,
}

fn from_v0(m: &TransactionResultMeta) -> Processed<'_> {
    Processed {
        hash: m.result.transaction_hash.0,
        result: &m.result.result,
        fee_processing: &m.fee_processing,
        apply: &m.tx_apply_processing,
        post_apply_fee: None,
    }
}

fn normalize_ledger(
    meta: &LedgerCloseMeta,
    network_id: [u8; 32],
) -> Result<NormalizedLedger, NormalizeError> {
    let (header, envelopes, processed): (
        &LedgerHeaderHistoryEntry,
        Vec<&TransactionEnvelope>,
        Vec<Processed>,
    ) = match meta {
        LedgerCloseMeta::V0(m) => (
            &m.ledger_header,
            m.tx_set.txs.iter().collect(),
            m.tx_processing.iter().map(from_v0).collect(),
        ),
        LedgerCloseMeta::V1(m) => (
            &m.ledger_header,
            generalized_envelopes(&m.tx_set),
            m.tx_processing.iter().map(from_v0).collect(),
        ),
        LedgerCloseMeta::V2(m) => (
            &m.ledger_header,
            generalized_envelopes(&m.tx_set),
            m.tx_processing
                .iter()
                .map(|m| Processed {
                    hash: m.result.transaction_hash.0,
                    result: &m.result.result,
                    fee_processing: &m.fee_processing,
                    apply: &m.tx_apply_processing,
                    post_apply_fee: Some(&m.post_tx_apply_fee_processing),
                })
                .collect(),
        ),
    };

    let mut by_hash: HashMap<[u8; 32], &TransactionEnvelope> = HashMap::new();
    for env in envelopes {
        by_hash.insert(env.hash(network_id).map_err(NormalizeError::Hash)?, env);
    }

    let transactions = processed
        .iter()
        .map(|p| {
            let env = by_hash
                .get(&p.hash)
                .ok_or_else(|| NormalizeError::MissingEnvelope(hex(&p.hash)))?;
            normalize_tx(p, env)
        })
        .collect::<Result<_, _>>()?;

    Ok(NormalizedLedger {
        sequence: header.header.ledger_seq,
        protocol: header.header.ledger_version,
        close_time: header.header.scp_value.close_time.0,
        transactions,
    })
}

fn generalized_envelopes(set: &GeneralizedTransactionSet) -> Vec<&TransactionEnvelope> {
    let GeneralizedTransactionSet::V1(set) = set;
    let mut out = Vec::new();
    for phase in set.phases.iter() {
        match phase {
            TransactionPhase::V0(components) => {
                for c in components.iter() {
                    let TxSetComponent::TxsetCompTxsMaybeDiscountedFee(c) = c;
                    out.extend(c.txs.iter());
                }
            }
            TransactionPhase::V1(parallel) => {
                for stage in parallel.execution_stages.iter() {
                    for cluster in stage.0.iter() {
                        out.extend(cluster.0.iter());
                    }
                }
            }
        }
    }
    out
}

/// Split a muxed account into its G... address and mux id.
fn account(m: &MuxedAccount) -> (String, Option<u64>) {
    match m {
        MuxedAccount::Ed25519(key) => (
            AccountId(PublicKey::PublicKeyTypeEd25519(key.clone())).to_string(),
            None,
        ),
        MuxedAccount::MuxedEd25519(med) => (
            AccountId(PublicKey::PublicKeyTypeEd25519(med.ed25519.clone())).to_string(),
            Some(med.id),
        ),
    }
}

fn destination(body: &OperationBody) -> Option<(String, Option<u64>)> {
    match body {
        OperationBody::Payment(op) => Some(account(&op.destination)),
        OperationBody::PathPaymentStrictReceive(op) => Some(account(&op.destination)),
        OperationBody::PathPaymentStrictSend(op) => Some(account(&op.destination)),
        OperationBody::AccountMerge(dest) => Some(account(dest)),
        OperationBody::CreateAccount(op) => Some((op.destination.to_string(), None)),
        _ => None,
    }
}

/// `native` or `CODE:ISSUER`.
pub fn asset_string(a: &Asset) -> String {
    match a {
        Asset::Native => "native".to_string(),
        Asset::CreditAlphanum4(x) => format!("{}:{}", x.asset_code, x.issuer),
        Asset::CreditAlphanum12(x) => format!("{}:{}", x.asset_code, x.issuer),
    }
}

fn trade(atom: &ClaimAtom) -> Trade {
    match atom {
        ClaimAtom::V0(a) => Trade {
            kind: "order_book".into(),
            seller: Some(
                AccountId(PublicKey::PublicKeyTypeEd25519(a.seller_ed25519.clone())).to_string(),
            ),
            offer_id: Some(a.offer_id),
            pool: None,
            asset_sold: asset_string(&a.asset_sold),
            amount_sold: a.amount_sold,
            asset_bought: asset_string(&a.asset_bought),
            amount_bought: a.amount_bought,
        },
        ClaimAtom::OrderBook(a) => Trade {
            kind: "order_book".into(),
            seller: Some(a.seller_id.to_string()),
            offer_id: Some(a.offer_id),
            pool: None,
            asset_sold: asset_string(&a.asset_sold),
            amount_sold: a.amount_sold,
            asset_bought: asset_string(&a.asset_bought),
            amount_bought: a.amount_bought,
        },
        ClaimAtom::LiquidityPool(a) => Trade {
            kind: "liquidity_pool".into(),
            seller: None,
            offer_id: None,
            pool: Some(a.liquidity_pool_id.to_string()),
            asset_sold: asset_string(&a.asset_sold),
            amount_sold: a.amount_sold,
            asset_bought: asset_string(&a.asset_bought),
            amount_bought: a.amount_bought,
        },
    }
}

/// Facts that only an operation's result holds.
#[derive(Default)]
struct ResultFacts {
    amount_received: Option<i64>,
    trades: Vec<Trade>,
    balance_id: Option<String>,
}

fn result_facts(r: &OperationResult) -> ResultFacts {
    let OperationResult::OpInner(tr) = r else {
        return ResultFacts::default();
    };
    match tr {
        OperationResultTr::PathPaymentStrictSend(PathPaymentStrictSendResult::Success(s)) => {
            ResultFacts {
                amount_received: Some(s.last.amount),
                trades: s.offers.iter().map(trade).collect(),
                ..Default::default()
            }
        }
        OperationResultTr::PathPaymentStrictReceive(PathPaymentStrictReceiveResult::Success(s)) => {
            ResultFacts {
                amount_received: Some(s.last.amount),
                trades: s.offers.iter().map(trade).collect(),
                ..Default::default()
            }
        }
        OperationResultTr::CreateClaimableBalance(CreateClaimableBalanceResult::Success(id)) => {
            ResultFacts {
                balance_id: Some(id.to_string()),
                ..Default::default()
            }
        }
        _ => ResultFacts::default(),
    }
}

fn claimants(body: &OperationBody) -> Vec<String> {
    match body {
        OperationBody::CreateClaimableBalance(op) => op
            .claimants
            .iter()
            .map(|c| {
                let Claimant::ClaimantTypeV0(c) = c;
                c.destination.to_string()
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Each operation's own ledger entry changes, by operation index.
fn op_changes(meta: &TransactionMeta) -> Vec<&LedgerEntryChanges> {
    match meta {
        TransactionMeta::V0(ops) => ops.iter().map(|o| &o.changes).collect(),
        TransactionMeta::V1(m) => m.operations.iter().map(|o| &o.changes).collect(),
        TransactionMeta::V2(m) => m.operations.iter().map(|o| &o.changes).collect(),
        TransactionMeta::V3(m) => m.operations.iter().map(|o| &o.changes).collect(),
        TransactionMeta::V4(m) => m.operations.iter().map(|o| &o.changes).collect(),
    }
}

fn sponsored(changes: Option<&&LedgerEntryChanges>) -> Vec<Sponsored> {
    let Some(changes) = changes else {
        return Vec::new();
    };
    changes
        .0
        .iter()
        .filter_map(|c| match c {
            LedgerEntryChange::Created(e) => match &e.ext {
                LedgerEntryExt::V1(v1) => v1.sponsoring_id.0.as_ref().map(|s| Sponsored {
                    entry: e.data.name().to_string(),
                    sponsor: s.to_string(),
                }),
                LedgerEntryExt::V0 => None,
            },
            _ => None,
        })
        .collect()
}

macro_rules! tr_result_name {
    ($tr:expr, $($variant:ident),* $(,)?) => {
        match $tr {
            $(OperationResultTr::$variant(r) => format!("{}{}", stringify!($variant), r.name()),)*
        }
    };
}

fn op_result_name(r: &OperationResult) -> String {
    match r {
        OperationResult::OpInner(tr) => tr_result_name!(
            tr,
            CreateAccount,
            Payment,
            PathPaymentStrictReceive,
            ManageSellOffer,
            CreatePassiveSellOffer,
            SetOptions,
            ChangeTrust,
            AllowTrust,
            AccountMerge,
            Inflation,
            ManageData,
            BumpSequence,
            ManageBuyOffer,
            PathPaymentStrictSend,
            CreateClaimableBalance,
            ClaimClaimableBalance,
            BeginSponsoringFutureReserves,
            EndSponsoringFutureReserves,
            RevokeSponsorship,
            Clawback,
            ClawbackClaimableBalance,
            SetTrustLineFlags,
            LiquidityPoolDeposit,
            LiquidityPoolWithdraw,
            InvokeHostFunction,
            ExtendFootprintTtl,
            RestoreFootprint,
        )
        .to_string(),
        other => other.name().to_string(),
    }
}

fn normalize_tx(p: &Processed, env: &TransactionEnvelope) -> Result<NormalizedTx, NormalizeError> {
    // Source, operations, and (for fee bumps) fee source and inner hash.
    let (fee_source, tx_source, ops, inner_hash): (
        MuxedAccount,
        MuxedAccount,
        &[Operation],
        Option<String>,
    ) = match env {
        TransactionEnvelope::TxV0(e) => {
            // V0 envelopes carry a bare ed25519 key.
            let src = MuxedAccount::Ed25519(e.tx.source_account_ed25519.clone());
            (src.clone(), src, e.tx.operations.as_slice(), None)
        }
        TransactionEnvelope::Tx(e) => (
            e.tx.source_account.clone(),
            e.tx.source_account.clone(),
            e.tx.operations.as_slice(),
            None,
        ),
        TransactionEnvelope::TxFeeBump(e) => {
            let FeeBumpTransactionInnerTx::Tx(inner) = &e.tx.inner_tx;
            let inner_hash = match &p.result.result {
                TransactionResultResult::TxFeeBumpInnerSuccess(pair)
                | TransactionResultResult::TxFeeBumpInnerFailed(pair) => {
                    Some(hex(&pair.transaction_hash.0))
                }
                _ => None,
            };
            (
                e.tx.fee_source.clone(),
                inner.tx.source_account.clone(),
                inner.tx.operations.as_slice(),
                inner_hash,
            )
        }
    };

    let (result, inner_result, op_results): (String, Option<String>, Option<Vec<String>>) =
        match &p.result.result {
            TransactionResultResult::TxSuccess(r) | TransactionResultResult::TxFailed(r) => (
                p.result.result.name().to_string(),
                None,
                Some(r.iter().map(op_result_name).collect()),
            ),
            TransactionResultResult::TxFeeBumpInnerSuccess(pair)
            | TransactionResultResult::TxFeeBumpInnerFailed(pair) => {
                let ops = match &pair.result.result {
                    InnerTransactionResultResult::TxSuccess(r)
                    | InnerTransactionResultResult::TxFailed(r) => {
                        Some(r.iter().map(op_result_name).collect())
                    }
                    _ => None,
                };
                (
                    p.result.result.name().to_string(),
                    Some(pair.result.result.name().to_string()),
                    ops,
                )
            }
            other => (other.name().to_string(), None, None),
        };
    let raw_results: Option<&[OperationResult]> = match &p.result.result {
        TransactionResultResult::TxSuccess(r) | TransactionResultResult::TxFailed(r) => {
            Some(r.as_slice())
        }
        TransactionResultResult::TxFeeBumpInnerSuccess(pair)
        | TransactionResultResult::TxFeeBumpInnerFailed(pair) => match &pair.result.result {
            InnerTransactionResultResult::TxSuccess(r)
            | InnerTransactionResultResult::TxFailed(r) => Some(r.as_slice()),
            _ => None,
        },
        _ => None,
    };
    let successful = matches!(
        p.result.result,
        TransactionResultResult::TxSuccess(_) | TransactionResultResult::TxFeeBumpInnerSuccess(_)
    );

    let (source, source_mux_id) = account(&tx_source);
    let (fee_source, fee_source_mux_id) = account(&fee_source);

    let per_op_changes = op_changes(p.apply);
    let operations = ops
        .iter()
        .enumerate()
        .map(|(i, op)| {
            let facts = raw_results
                .as_ref()
                .and_then(|r| r.get(i))
                .map(result_facts)
                .unwrap_or_default();
            let (src, mux) = op
                .source_account
                .as_ref()
                .map_or_else(|| account(&tx_source), account);
            let (destination, destination_mux_id) = match destination(&op.body) {
                Some((d, m)) => (Some(d), m),
                None => (None, None),
            };
            NormalizedOp {
                index: i,
                kind: op.body.name().to_string(),
                source: src,
                source_mux_id: mux,
                destination,
                destination_mux_id,
                result: op_results.as_ref().and_then(|r| r.get(i).cloned()),
                amount_received: facts.amount_received,
                trades: facts.trades,
                balance_id: facts.balance_id,
                claimants: claimants(&op.body),
                sponsored: sponsored(per_op_changes.get(i)),
            }
        })
        .collect();

    let mut participants = BTreeSet::new();
    collect_participants(p.fee_processing, &mut participants);
    if let Some(post) = p.post_apply_fee {
        collect_participants(post, &mut participants);
    }
    for changes in meta_changes(p.apply) {
        collect_participants(changes, &mut participants);
    }

    Ok(NormalizedTx {
        hash: hex(&p.hash),
        inner_hash,
        fee_source,
        fee_source_mux_id,
        source,
        source_mux_id,
        fee_charged: p.result.fee_charged,
        successful,
        result,
        inner_result,
        operations,
        events: events(p.apply)?,
        participants: participants.into_iter().collect(),
    })
}

/// Every set of ledger entry changes in a transaction's apply meta.
fn meta_changes(meta: &TransactionMeta) -> Vec<&LedgerEntryChanges> {
    match meta {
        TransactionMeta::V0(ops) => ops.iter().map(|o| &o.changes).collect(),
        TransactionMeta::V1(m) => std::iter::once(&m.tx_changes)
            .chain(m.operations.iter().map(|o| &o.changes))
            .collect(),
        TransactionMeta::V2(m) => std::iter::once(&m.tx_changes_before)
            .chain(m.operations.iter().map(|o| &o.changes))
            .chain(std::iter::once(&m.tx_changes_after))
            .collect(),
        TransactionMeta::V3(m) => std::iter::once(&m.tx_changes_before)
            .chain(m.operations.iter().map(|o| &o.changes))
            .chain(std::iter::once(&m.tx_changes_after))
            .collect(),
        TransactionMeta::V4(m) => std::iter::once(&m.tx_changes_before)
            .chain(m.operations.iter().map(|o| &o.changes))
            .chain(std::iter::once(&m.tx_changes_after))
            .collect(),
    }
}

fn entry_account(entry: &LedgerEntry) -> Option<String> {
    match &entry.data {
        LedgerEntryData::Account(a) => Some(a.account_id.to_string()),
        LedgerEntryData::Trustline(t) => Some(t.account_id.to_string()),
        _ => None,
    }
}

fn key_account(key: &LedgerKey) -> Option<String> {
    match key {
        LedgerKey::Account(a) => Some(a.account_id.to_string()),
        LedgerKey::Trustline(t) => Some(t.account_id.to_string()),
        _ => None,
    }
}

fn collect_participants(changes: &LedgerEntryChanges, out: &mut BTreeSet<String>) {
    for change in changes.0.iter() {
        let who = match change {
            // A `State` entry is the value before a change, so it only matters
            // together with the change that follows it.
            LedgerEntryChange::State(_) => None,
            LedgerEntryChange::Created(e)
            | LedgerEntryChange::Updated(e)
            | LedgerEntryChange::Restored(e) => entry_account(e),
            LedgerEntryChange::Removed(k) => key_account(k),
        };
        if let Some(who) = who {
            out.insert(who);
        }
    }
}

fn event(
    e: &ContractEvent,
    operation: Option<usize>,
    stage: Option<String>,
) -> Result<NormalizedEvent, NormalizeError> {
    let ContractEventBody::V0(body) = &e.body;
    let enc = |v: &stellar_xdr::ScVal| {
        v.to_xdr_base64(Limits::none())
            .map_err(NormalizeError::Encode)
    };
    Ok(NormalizedEvent {
        operation,
        stage,
        contract: e.contract_id.as_ref().map(|c| c.to_string()),
        kind: e.type_.name().to_string(),
        topics: body.topics.iter().map(enc).collect::<Result<_, _>>()?,
        data: enc(&body.data)?,
    })
}

/// Contract and system events, in emission order. Diagnostic events are left
/// out on purpose: they are debugging output, not ledger history.
fn events(meta: &TransactionMeta) -> Result<Vec<NormalizedEvent>, NormalizeError> {
    let mut out = Vec::new();
    match meta {
        TransactionMeta::V3(m) => {
            if let Some(s) = &m.soroban_meta {
                // Before protocol 23, a Soroban transaction has exactly one operation.
                for e in s.events.iter() {
                    out.push(event(e, Some(0), None)?);
                }
            }
        }
        TransactionMeta::V4(m) => {
            for (i, op) in m.operations.iter().enumerate() {
                for e in op.events.iter() {
                    out.push(event(e, Some(i), None)?);
                }
            }
            for te in m.events.iter() {
                out.push(event(&te.event, None, Some(te.stage.name().to_string()))?);
            }
        }
        _ => {}
    }
    Ok(out)
}
