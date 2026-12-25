//! Hand-written checks on the synthetic cases. `expected.json` comes from the
//! normalizer, so these tests state the intended facts independently: if the
//! normalizer and the builders drift apart, one of these fails.

use oddledger_corpus::normalize::normalize;
use oddledger_corpus::SYNTHETIC_PASSPHRASE;
use oddledger_gen::{account_id, fee_bump_payment, muxed_account_payment, BASE_FEE};

#[test]
fn fee_bump_records_both_hashes_and_the_right_payer() {
    let n = normalize(&fee_bump_payment(), SYNTHETIC_PASSPHRASE).unwrap();
    let tx = &n.ledgers[0].transactions[0];
    let (a, b, c) = (
        account_id(0xA1).to_string(),
        account_id(0xB2).to_string(),
        account_id(0xC3).to_string(),
    );

    let inner = tx
        .inner_hash
        .as_deref()
        .expect("a fee bump has an inner hash");
    assert_ne!(tx.hash, inner, "outer and inner hash must differ");
    assert_eq!(tx.fee_source, a, "the fee source pays");
    assert_eq!(tx.source, b, "the inner source stays the source");
    assert_eq!(tx.fee_charged, 2 * BASE_FEE);
    assert!(tx.successful);
    assert_eq!(tx.result, "TxFeeBumpInnerSuccess");
    assert_eq!(tx.inner_result.as_deref(), Some("TxSuccess"));

    let op = &tx.operations[0];
    assert_eq!(op.source, b);
    assert_eq!(op.destination.as_deref(), Some(c.as_str()));
    assert_eq!(op.result.as_deref(), Some("PaymentSuccess"));

    // A never appears in the operation, only in fee processing.
    assert_eq!(tx.participants, {
        let mut v = vec![a, b, c];
        v.sort();
        v
    });
}

#[test]
fn muxed_payment_keeps_mux_ids_and_base_accounts() {
    let n = normalize(&muxed_account_payment(), SYNTHETIC_PASSPHRASE).unwrap();
    let tx = &n.ledgers[0].transactions[0];
    let (b, c) = (account_id(0xB2).to_string(), account_id(0xC3).to_string());

    assert!(tx.inner_hash.is_none());
    assert_eq!(tx.source, b);
    assert_eq!(tx.source_mux_id, Some(7));
    assert_eq!(tx.fee_source_mux_id, Some(7));

    let ops = &tx.operations;
    assert_eq!(ops.len(), 2);
    assert_eq!(
        (ops[0].source_mux_id, ops[0].destination_mux_id),
        (Some(7), Some(42))
    );
    assert_eq!(
        (ops[1].source_mux_id, ops[1].destination_mux_id),
        (Some(9), None)
    );
    for op in ops {
        assert_eq!(op.source, b);
        assert_eq!(op.destination.as_deref(), Some(c.as_str()));
        assert!(
            op.source.starts_with('G'),
            "never an M... address as the account"
        );
    }
    assert_eq!(tx.participants, vec![b, c]);
}

#[test]
fn a_different_passphrase_does_not_match_the_hashes() {
    let err = normalize(&fee_bump_payment(), "Test SDF Network ; September 2015");
    assert!(err.is_err(), "hashes are tied to the network passphrase");
}

#[test]
fn committed_expected_files_match_the_builders() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/cases");
    for (id, build) in oddledger_gen::builders() {
        let committed: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(root.join(id).join("expected.json")).unwrap(),
        )
        .unwrap();
        let fresh =
            serde_json::to_value(normalize(&build(), SYNTHETIC_PASSPHRASE).unwrap()).unwrap();
        assert_eq!(
            committed, fresh,
            "{id}: run `cargo run -p oddledger-gen` and commit the result"
        );
    }
}

#[test]
fn sponsored_balance_records_id_claimants_and_sponsor() {
    use oddledger_gen::{claimable_balance_id, sponsored_claimable_balance};
    let n = normalize(&sponsored_claimable_balance(), SYNTHETIC_PASSPHRASE).unwrap();
    let tx = &n.ledgers[0].transactions[0];
    let (s, b, c) = (
        account_id(0xD4).to_string(),
        account_id(0xB2).to_string(),
        account_id(0xC3).to_string(),
    );
    let kinds: Vec<_> = tx.operations.iter().map(|o| o.kind.as_str()).collect();
    assert_eq!(
        kinds,
        [
            "BeginSponsoringFutureReserves",
            "CreateClaimableBalance",
            "EndSponsoringFutureReserves"
        ]
    );
    assert_eq!(
        tx.operations[0].source, s,
        "the sponsor begins the sandwich"
    );

    let create = &tx.operations[1];
    assert_eq!(create.source, b);
    assert_eq!(
        create.balance_id.as_deref(),
        Some(claimable_balance_id(0xB2, 21, 1).to_string().as_str()),
        "the balance id comes from the result"
    );
    assert_eq!(create.claimants, vec![c.clone()]);
    assert_eq!(create.sponsored.len(), 1);
    assert_eq!(create.sponsored[0].entry, "ClaimableBalance");
    assert_eq!(create.sponsored[0].sponsor, s);

    // The claimant's own account doesn't change, so C isn't a participant.
    assert!(!tx.participants.contains(&c));
    assert!(tx.participants.contains(&s));
    assert!(tx.participants.contains(&b));
}

#[test]
fn path_payment_records_every_fill_and_the_amount_received() {
    use oddledger_gen::{path_payment_through_pool, usd, XLM};
    let n = normalize(&path_payment_through_pool(), SYNTHETIC_PASSPHRASE).unwrap();
    let tx = &n.ledgers[0].transactions[0];
    let op = &tx.operations[0];
    let usd = format!("USD:{}", usd().issuer);

    assert_eq!(op.kind, "PathPaymentStrictSend");
    assert_eq!(op.result.as_deref(), Some("PathPaymentStrictSendSuccess"));
    assert_eq!(
        op.amount_received,
        Some(96 * XLM + XLM / 2),
        "not the 90 USD minimum"
    );
    assert_eq!(op.trades.len(), 2);

    let book = &op.trades[0];
    assert_eq!(book.kind, "order_book");
    assert_eq!(
        book.seller.as_deref(),
        Some(account_id(0xF6).to_string().as_str())
    );
    assert_eq!(book.offer_id, Some(77));
    assert_eq!(
        (book.asset_sold.as_str(), book.amount_sold),
        (usd.as_str(), 39 * XLM)
    );
    assert_eq!(
        (book.asset_bought.as_str(), book.amount_bought),
        ("native", 40 * XLM)
    );

    let pool = &op.trades[1];
    assert_eq!(pool.kind, "liquidity_pool");
    assert!(pool.seller.is_none() && pool.offer_id.is_none());
    assert!(pool.pool.is_some());
    assert_eq!(pool.amount_bought, 60 * XLM);

    let total_sold: i64 = op.trades.iter().map(|t| t.amount_sold).sum();
    assert_eq!(
        Some(total_sold),
        op.amount_received,
        "fills add up to what C got"
    );

    // The offer owner is a participant even though the envelope never names them.
    assert!(tx.participants.contains(&account_id(0xF6).to_string()));
    assert!(
        !tx.participants.contains(&account_id(0xE5).to_string()),
        "the issuer doesn't change"
    );
}
