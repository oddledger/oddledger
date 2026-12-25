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
use sha2::{Digest, Sha256};
use stellar_xdr::{
    AccountEntry, AccountId, AlphaNum4, Asset, AssetCode4, BeginSponsoringFutureReservesOp,
    BeginSponsoringFutureReservesResult, ClaimAtom, ClaimLiquidityAtom, ClaimOfferAtom,
    ClaimPredicate, ClaimableBalanceEntry, ClaimableBalanceId, Claimant, ClaimantV0,
    CreateClaimableBalanceOp, CreateClaimableBalanceResult, EndSponsoringFutureReservesResult,
    FeeBumpTransaction, FeeBumpTransactionEnvelope, FeeBumpTransactionExt,
    FeeBumpTransactionInnerTx, GeneralizedTransactionSet, Hash, HashIdPreimage,
    HashIdPreimageOperationId, InnerTransactionResult, InnerTransactionResultExt,
    InnerTransactionResultPair, InnerTransactionResultResult, LedgerCloseMeta, LedgerCloseMetaExt,
    LedgerCloseMetaV1, LedgerEntry, LedgerEntryChange, LedgerEntryChanges, LedgerEntryData,
    LedgerEntryExt, LedgerEntryExtensionV1, LedgerHeader, LedgerHeaderHistoryEntry, Limits, Memo,
    MuxedAccount, MuxedAccountMed25519, Operation, OperationBody, OperationMeta, OperationResult,
    OperationResultTr, PathPaymentStrictSendOp, PathPaymentStrictSendResult,
    PathPaymentStrictSendResultSuccess, PaymentOp, PaymentResult, PoolId, Preconditions, PublicKey,
    SequenceNumber, SimplePaymentResult, SponsorshipDescriptor, StellarValue, TimePoint,
    Transaction, TransactionEnvelope, TransactionExt, TransactionMeta, TransactionMetaV3,
    TransactionPhase, TransactionResult, TransactionResultExt, TransactionResultMeta,
    TransactionResultPair, TransactionResultResult, TransactionSetV1, TransactionV1Envelope,
    TrustLineAsset, TrustLineEntry, TxSetComponent, TxSetComponentTxsMaybeDiscountedFee, Uint256,
    WriteXdr,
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

fn trustline_entry(byte: u8, asset: &AlphaNum4, balance: i64, last_modified: u32) -> LedgerEntry {
    LedgerEntry {
        last_modified_ledger_seq: last_modified,
        data: LedgerEntryData::Trustline(TrustLineEntry {
            account_id: account_id(byte),
            asset: TrustLineAsset::CreditAlphanum4(asset.clone()),
            balance,
            limit: i64::MAX,
            ..Default::default()
        }),
        ext: LedgerEntryExt::V0,
    }
}

fn trustline_change(
    byte: u8,
    asset: &AlphaNum4,
    before: i64,
    after: i64,
    ledger: u32,
) -> [LedgerEntryChange; 2] {
    [
        LedgerEntryChange::State(trustline_entry(byte, asset, before, ledger - 1)),
        LedgerEntryChange::Updated(trustline_entry(byte, asset, after, ledger)),
    ]
}

/// A transaction's processing with a successful result.
fn processed(
    env: &TransactionEnvelope,
    fee_charged: i64,
    results: Vec<OperationResult>,
    fee_processing: LedgerEntryChanges,
    meta: TransactionMeta,
) -> TransactionResultMeta {
    TransactionResultMeta {
        result: TransactionResultPair {
            transaction_hash: Hash(hash(env)),
            result: TransactionResult {
                fee_charged,
                result: TransactionResultResult::TxSuccess(
                    results.try_into().expect("at most 100 results"),
                ),
                ext: TransactionResultExt::V0,
            },
        },
        fee_processing,
        tx_apply_processing: meta,
    }
}

fn v3_meta(
    tx_changes_before: LedgerEntryChanges,
    ops: Vec<Vec<LedgerEntryChange>>,
) -> TransactionMeta {
    TransactionMeta::V3(TransactionMetaV3 {
        tx_changes_before,
        operations: ops
            .into_iter()
            .map(|c| OperationMeta {
                changes: changes(c),
            })
            .collect::<Vec<_>>()
            .try_into()
            .expect("at most 100 operations"),
        ..Default::default()
    })
}

/// The id a claimable balance gets: SHA-256 of the operation id preimage.
pub fn claimable_balance_id(source: u8, seq: i64, op_index: u32) -> ClaimableBalanceId {
    let preimage = HashIdPreimage::OpId(HashIdPreimageOperationId {
        source_account: account_id(source),
        seq_num: SequenceNumber(seq),
        op_num: op_index,
    });
    let bytes = preimage.to_xdr(Limits::none()).expect("preimage encodes");
    ClaimableBalanceId::ClaimableBalanceIdTypeV0(Hash(Sha256::digest(bytes).into()))
}

/// Sponsorship case: S (0xD4) sponsors the reserve of a claimable balance
/// that B (0xB2) creates for C (0xC3), between Begin and End sponsoring.
pub fn sponsored_claimable_balance() -> Vec<LedgerCloseMeta> {
    let seq = 3000;
    let (s_, b, c) = (0xD4, 0xB2, 0xC3);
    let tx_seq = 21;
    let ops = vec![
        Operation {
            source_account: Some(g(s_)),
            body: OperationBody::BeginSponsoringFutureReserves(BeginSponsoringFutureReservesOp {
                sponsored_id: account_id(b),
            }),
        },
        Operation {
            source_account: None,
            body: OperationBody::CreateClaimableBalance(CreateClaimableBalanceOp {
                asset: Asset::Native,
                amount: 5 * XLM,
                claimants: vec![Claimant::ClaimantTypeV0(ClaimantV0 {
                    destination: account_id(c),
                    predicate: ClaimPredicate::Unconditional,
                })]
                .try_into()
                .expect("one claimant"),
            }),
        },
        Operation {
            source_account: None,
            body: OperationBody::EndSponsoringFutureReserves,
        },
    ];
    let env = TransactionEnvelope::Tx(TransactionV1Envelope {
        tx: transaction(g(b), tx_seq, ops),
        signatures: Default::default(),
    });
    let fee_charged = 3 * BASE_FEE;
    let balance_id = claimable_balance_id(b, tx_seq, 1);
    let start_b = 20 * XLM;
    let b0 = start_b - fee_charged;

    let balance_entry = LedgerEntry {
        last_modified_ledger_seq: seq,
        data: LedgerEntryData::ClaimableBalance(ClaimableBalanceEntry {
            balance_id: balance_id.clone(),
            claimants: vec![Claimant::ClaimantTypeV0(ClaimantV0 {
                destination: account_id(c),
                predicate: ClaimPredicate::Unconditional,
            })]
            .try_into()
            .expect("one claimant"),
            asset: Asset::Native,
            amount: 5 * XLM,
            ext: Default::default(),
        }),
        ext: LedgerEntryExt::V1(LedgerEntryExtensionV1 {
            sponsoring_id: SponsorshipDescriptor(Some(account_id(s_))),
            ext: Default::default(),
        }),
    };
    let mut op1 = account_change(b, (b0, tx_seq), (b0 - 5 * XLM, tx_seq), seq).to_vec();
    op1.push(LedgerEntryChange::Created(balance_entry));
    // The sponsor's account changes too: it now carries the balance's reserve.
    op1.extend(account_change(s_, (40 * XLM, 3), (40 * XLM, 3), seq));

    let meta = v3_meta(
        changes(account_change(b, (b0, tx_seq - 1), (b0, tx_seq), seq).to_vec()),
        vec![
            Vec::new(),
            op1,
            account_change(b, (b0 - 5 * XLM, tx_seq), (b0 - 5 * XLM, tx_seq), seq).to_vec(),
        ],
    );
    let results = vec![
        OperationResult::OpInner(OperationResultTr::BeginSponsoringFutureReserves(
            BeginSponsoringFutureReservesResult::Success,
        )),
        OperationResult::OpInner(OperationResultTr::CreateClaimableBalance(
            CreateClaimableBalanceResult::Success(balance_id),
        )),
        OperationResult::OpInner(OperationResultTr::EndSponsoringFutureReserves(
            EndSponsoringFutureReservesResult::Success,
        )),
    ];
    let fee = changes(account_change(b, (start_b, tx_seq - 1), (b0, tx_seq - 1), seq).to_vec());
    let p = processed(&env, fee_charged, results, fee, meta);
    vec![ledger(seq, env, p)]
}

/// The USD asset that I (0xE5) issues.
pub fn usd() -> AlphaNum4 {
    AlphaNum4 {
        asset_code: AssetCode4(*b"USD\0"),
        issuer: account_id(0xE5),
    }
}

/// Path payment case: B (0xB2) sends 100 XLM, strict send, and C (0xC3)
/// receives USD. The path fills 40 XLM against O's (0xF6) order book offer
/// and 60 XLM against a liquidity pool.
pub fn path_payment_through_pool() -> Vec<LedgerCloseMeta> {
    let seq = 4000;
    let (b, c, o) = (0xB2, 0xC3, 0xF6);
    let usd = usd();
    let tx_seq = 33;
    let (from_offer, from_pool) = (39 * XLM, 57 * XLM + XLM / 2);
    let received = from_offer + from_pool;
    let op = Operation {
        source_account: None,
        body: OperationBody::PathPaymentStrictSend(PathPaymentStrictSendOp {
            send_asset: Asset::Native,
            send_amount: 100 * XLM,
            destination: g(c),
            dest_asset: Asset::CreditAlphanum4(usd.clone()),
            dest_min: 90 * XLM,
            path: Default::default(),
        }),
    };
    let env = TransactionEnvelope::Tx(TransactionV1Envelope {
        tx: transaction(g(b), tx_seq, vec![op]),
        signatures: Default::default(),
    });
    let pool = PoolId(Hash([0x9F; 32]));
    let atoms = vec![
        ClaimAtom::OrderBook(ClaimOfferAtom {
            seller_id: account_id(o),
            offer_id: 77,
            asset_sold: Asset::CreditAlphanum4(usd.clone()),
            amount_sold: from_offer,
            asset_bought: Asset::Native,
            amount_bought: 40 * XLM,
        }),
        ClaimAtom::LiquidityPool(ClaimLiquidityAtom {
            liquidity_pool_id: pool,
            asset_sold: Asset::CreditAlphanum4(usd.clone()),
            amount_sold: from_pool,
            asset_bought: Asset::Native,
            amount_bought: 60 * XLM,
        }),
    ];
    let result = OperationResult::OpInner(OperationResultTr::PathPaymentStrictSend(
        PathPaymentStrictSendResult::Success(PathPaymentStrictSendResultSuccess {
            offers: atoms.try_into().expect("two fills"),
            last: SimplePaymentResult {
                destination: account_id(c),
                asset: Asset::CreditAlphanum4(usd.clone()),
                amount: received,
            },
        }),
    ));
    let fee_charged = BASE_FEE;
    let start_b = 500 * XLM;
    let b0 = start_b - fee_charged;
    let mut op_changes = account_change(b, (b0, tx_seq), (b0 - 100 * XLM, tx_seq), seq).to_vec();
    // The offer owner gets XLM and gives USD. Only the entries a reader
    // needs are shown; the offer and pool entries are left out.
    op_changes.extend(account_change(o, (10 * XLM, 8), (50 * XLM, 8), seq));
    op_changes.extend(trustline_change(
        o,
        &usd,
        1_000 * XLM,
        1_000 * XLM - from_offer,
        seq,
    ));
    op_changes.extend(trustline_change(c, &usd, 0, received, seq));
    let meta = v3_meta(
        changes(account_change(b, (b0, tx_seq - 1), (b0, tx_seq), seq).to_vec()),
        vec![op_changes],
    );
    let fee = changes(account_change(b, (start_b, tx_seq - 1), (b0, tx_seq - 1), seq).to_vec());
    let p = processed(&env, fee_charged, vec![result], fee, meta);
    vec![ledger(seq, env, p)]
}

/// Every synthetic case this crate can build, by case id.
pub fn builders() -> Vec<(&'static str, Builder)> {
    vec![
        ("fee-bump-payment", fee_bump_payment),
        ("muxed-account-payment", muxed_account_payment),
        ("sponsored-claimable-balance", sponsored_claimable_balance),
        ("path-payment-through-pool", path_payment_through_pool),
    ]
}
