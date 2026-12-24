//! Builders for synthetic ledgers.
//!
//! A synthetic ledger is a structurally valid `LedgerCloseMeta` built from
//! XDR types, hashed with [`SYNTHETIC_PASSPHRASE`] so no real network would
//! accept its transactions. Signatures are left empty: Oddledger tests what
//! readers of the ledger record, not signature checking.
//!
//! Each builder returns the ledgers for one case. Balances, fees and sequence
//! numbers are chosen to be internally consistent, so the ledger entry
//! changes add up the way a real ledger's would.

use oddledger_corpus::normalize::network_id;
use oddledger_corpus::SYNTHETIC_PASSPHRASE;
use stellar_xdr::{
    AccountEntry, AccountId, Asset, FeeBumpTransaction, FeeBumpTransactionEnvelope,
    FeeBumpTransactionExt, FeeBumpTransactionInnerTx, GeneralizedTransactionSet, Hash,
    InnerTransactionResult, InnerTransactionResultExt, InnerTransactionResultPair,
    InnerTransactionResultResult, LedgerCloseMeta, LedgerCloseMetaExt, LedgerCloseMetaV1,
    LedgerEntry, LedgerEntryChange, LedgerEntryChanges, LedgerEntryData, LedgerEntryExt,
    LedgerHeader, LedgerHeaderHistoryEntry, Memo, MuxedAccount, MuxedAccountMed25519, Operation,
    OperationBody, OperationMeta, OperationResult, OperationResultTr, PaymentOp, PaymentResult,
    Preconditions, PublicKey, SequenceNumber, StellarValue, TimePoint, Transaction,
    TransactionEnvelope, TransactionExt, TransactionMeta, TransactionMetaV3, TransactionPhase,
    TransactionResult, TransactionResultExt, TransactionResultMeta, TransactionResultPair,
    TransactionResultResult, TransactionSetV1, TransactionV1Envelope, TxSetComponent,
    TxSetComponentTxsMaybeDiscountedFee, Uint256,
};

/// Protocol version the synthetic ledgers claim.
pub const PROTOCOL: u32 = 23;
/// Base fee per operation, in stroops.
pub const BASE_FEE: i64 = 100;
/// One lumen in stroops.
pub const XLM: i64 = 10_000_000;

/// A fixed test key. Not a real key pair: nothing here is ever signed.
pub fn key(byte: u8) -> Uint256 {
    Uint256([byte; 32])
}

pub fn account_id(byte: u8) -> AccountId {
    AccountId(PublicKey::PublicKeyTypeEd25519(key(byte)))
}

pub fn g(byte: u8) -> MuxedAccount {
    MuxedAccount::Ed25519(key(byte))
}

pub fn m(byte: u8, id: u64) -> MuxedAccount {
    MuxedAccount::MuxedEd25519(MuxedAccountMed25519 {
        id,
        ed25519: key(byte),
    })
}

fn account_entry(byte: u8, balance: i64, seq: i64, last_modified: u32) -> LedgerEntry {
    LedgerEntry {
        last_modified_ledger_seq: last_modified,
        data: LedgerEntryData::Account(AccountEntry {
            account_id: account_id(byte),
            balance,
            seq_num: SequenceNumber(seq),
            ..Default::default()
        }),
        ext: LedgerEntryExt::V0,
    }
}

/// A `State` then `Updated` pair for one account, as the meta records a change.
fn account_change(
    byte: u8,
    before: (i64, i64),
    after: (i64, i64),
    ledger: u32,
) -> [LedgerEntryChange; 2] {
    [
        LedgerEntryChange::State(account_entry(byte, before.0, before.1, ledger - 1)),
        LedgerEntryChange::Updated(account_entry(byte, after.0, after.1, ledger)),
    ]
}

fn changes(list: Vec<LedgerEntryChange>) -> LedgerEntryChanges {
    LedgerEntryChanges(list.try_into().expect("few changes"))
}

fn payment(destination: MuxedAccount, amount: i64, source: Option<MuxedAccount>) -> Operation {
    Operation {
        source_account: source,
        body: OperationBody::Payment(PaymentOp {
            destination,
            asset: Asset::Native,
            amount,
        }),
    }
}

fn payment_success() -> OperationResult {
    OperationResult::OpInner(OperationResultTr::Payment(PaymentResult::Success))
}

fn transaction(source: MuxedAccount, seq: i64, ops: Vec<Operation>) -> Transaction {
    let fee = u32::try_from(BASE_FEE).expect("small") * u32::try_from(ops.len()).expect("small");
    Transaction {
        source_account: source,
        fee,
        seq_num: SequenceNumber(seq),
        cond: Preconditions::None,
        memo: Memo::None,
        operations: ops.try_into().expect("at most 100 operations"),
        ext: TransactionExt::V0,
    }
}

fn hash(env: &TransactionEnvelope) -> [u8; 32] {
    env.hash(network_id(SYNTHETIC_PASSPHRASE))
        .expect("envelope encodes")
}

/// Wrap one processed transaction into a ledger.
fn ledger(
    seq: u32,
    env: TransactionEnvelope,
    processing: TransactionResultMeta,
) -> LedgerCloseMeta {
    let header = LedgerHeaderHistoryEntry {
        header: LedgerHeader {
            ledger_version: PROTOCOL,
            ledger_seq: seq,
            base_fee: u32::try_from(BASE_FEE).expect("small"),
            scp_value: StellarValue {
                // 2026-12-01T00:00:00Z plus five seconds per ledger.
                close_time: TimePoint(1_796_083_200 + u64::from(seq) * 5),
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };
    let component =
        TxSetComponent::TxsetCompTxsMaybeDiscountedFee(TxSetComponentTxsMaybeDiscountedFee {
            base_fee: Some(BASE_FEE),
            txs: vec![env].try_into().expect("one transaction"),
        });
    let tx_set = GeneralizedTransactionSet::V1(TransactionSetV1 {
        previous_ledger_hash: Hash([0; 32]),
        phases: vec![
            TransactionPhase::V0(vec![component].try_into().expect("one component")),
            TransactionPhase::V0(Default::default()),
        ]
        .try_into()
        .expect("two phases"),
    });
    LedgerCloseMeta::V1(LedgerCloseMetaV1 {
        ext: LedgerCloseMetaExt::V0,
        ledger_header: header,
        tx_set,
        tx_processing: vec![processing].try_into().expect("one transaction"),
        ..Default::default()
    })
}

/// Fee-bump case: account A (0xA1) pays the fee for B's (0xB2) payment of
/// 10 XLM to C (0xC3).
pub fn fee_bump_payment() -> Vec<LedgerCloseMeta> {
    let seq = 1000;
    let (a, b, c) = (0xA1, 0xB2, 0xC3);
    let inner_tx = transaction(g(b), 5, vec![payment(g(c), 10 * XLM, None)]);
    let inner_env = TransactionV1Envelope {
        tx: inner_tx,
        signatures: Default::default(),
    };
    let inner_hash = hash(&TransactionEnvelope::Tx(inner_env.clone()));
    // A fee bump pays for one more operation than the inner transaction has.
    let fee_charged = BASE_FEE * 2;
    let env = TransactionEnvelope::TxFeeBump(FeeBumpTransactionEnvelope {
        tx: FeeBumpTransaction {
            fee_source: g(a),
            fee: 4 * BASE_FEE,
            inner_tx: FeeBumpTransactionInnerTx::Tx(inner_env),
            ext: FeeBumpTransactionExt::V0,
        },
        signatures: Default::default(),
    });
    let outer_hash = hash(&env);

    let result = TransactionResult {
        fee_charged,
        result: TransactionResultResult::TxFeeBumpInnerSuccess(InnerTransactionResultPair {
            transaction_hash: Hash(inner_hash),
            result: InnerTransactionResult {
                // The inner result reports no fee: the fee source paid it all.
                fee_charged: 0,
                result: InnerTransactionResultResult::TxSuccess(
                    vec![payment_success()].try_into().expect("one result"),
                ),
                ext: InnerTransactionResultExt::V0,
            },
        }),
        ext: TransactionResultExt::V0,
    };

    let fee_processing =
        changes(account_change(a, (100 * XLM, 9), (100 * XLM - fee_charged, 9), seq).to_vec());
    let seq_bump = changes(account_change(b, (50 * XLM, 4), (50 * XLM, 5), seq).to_vec());
    let mut op_changes = account_change(b, (50 * XLM, 5), (40 * XLM, 5), seq).to_vec();
    op_changes.extend(account_change(c, (5 * XLM, 2), (15 * XLM, 2), seq));
    let meta = TransactionMeta::V3(TransactionMetaV3 {
        tx_changes_before: seq_bump,
        operations: vec![OperationMeta {
            changes: changes(op_changes),
        }]
        .try_into()
        .expect("one operation"),
        ..Default::default()
    });

    vec![ledger(
        seq,
        env,
        TransactionResultMeta {
            result: TransactionResultPair {
                transaction_hash: Hash(outer_hash),
                result,
            },
            fee_processing,
            tx_apply_processing: meta,
        },
    )]
}

/// Muxed case: B (0xB2) sends from M-address id 7 to C (0xC3) at M-address
/// id 42, then from M-address id 9 (set on the operation) to C's plain
/// G-address.
pub fn muxed_account_payment() -> Vec<LedgerCloseMeta> {
    let seq = 2000;
    let (b, c) = (0xB2, 0xC3);
    let tx = transaction(
        m(b, 7),
        12,
        vec![
            payment(m(c, 42), 3 * XLM, None),
            payment(g(c), 2 * XLM, Some(m(b, 9))),
        ],
    );
    let fee_charged = BASE_FEE * 2;
    let env = TransactionEnvelope::Tx(TransactionV1Envelope {
        tx,
        signatures: Default::default(),
    });
    let tx_hash = hash(&env);

    let result = TransactionResult {
        fee_charged,
        result: TransactionResultResult::TxSuccess(
            vec![payment_success(), payment_success()]
                .try_into()
                .expect("two results"),
        ),
        ext: TransactionResultExt::V0,
    };
    let start_b = 30 * XLM;
    let fee_processing =
        changes(account_change(b, (start_b, 11), (start_b - fee_charged, 11), seq).to_vec());
    let b0 = start_b - fee_charged;
    let seq_bump = changes(account_change(b, (b0, 11), (b0, 12), seq).to_vec());
    let mut op0 = account_change(b, (b0, 12), (b0 - 3 * XLM, 12), seq).to_vec();
    op0.extend(account_change(c, (XLM, 3), (4 * XLM, 3), seq));
    let mut op1 = account_change(b, (b0 - 3 * XLM, 12), (b0 - 5 * XLM, 12), seq).to_vec();
    op1.extend(account_change(c, (4 * XLM, 3), (6 * XLM, 3), seq));
    let meta = TransactionMeta::V3(TransactionMetaV3 {
        tx_changes_before: seq_bump,
        operations: vec![
            OperationMeta {
                changes: changes(op0),
            },
            OperationMeta {
                changes: changes(op1),
            },
        ]
        .try_into()
        .expect("two operations"),
        ..Default::default()
    });

    vec![ledger(
        seq,
        env,
        TransactionResultMeta {
            result: TransactionResultPair {
                transaction_hash: Hash(tx_hash),
                result,
            },
            fee_processing,
            tx_apply_processing: meta,
        },
    )]
}

/// A function that builds one case's ledgers.
pub type Builder = fn() -> Vec<LedgerCloseMeta>;

/// Every synthetic case this crate can build, by case id.
pub fn builders() -> Vec<(&'static str, Builder)> {
    vec![
        ("fee-bump-payment", fee_bump_payment),
        ("muxed-account-payment", muxed_account_payment),
    ]
}
