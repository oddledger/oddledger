#!/usr/bin/env node
// Oddledger conformance runner for the Stellar JavaScript SDK.
//
// Works as a replay adapter: reads base64 LedgerCloseMeta lines on stdin,
// takes the network passphrase from ODDLEDGER_NETWORK_PASSPHRASE, decodes
// everything with @stellar/stellar-base, and prints the normalized view.
//
// It fills only the fields listed in README.md, so run it with
// `oddledger replay --partial`. Every field it does fill is computed by the
// SDK itself (hashes included), so a difference is a real disagreement
// between the JavaScript SDK and the Rust XDR library.

'use strict';

const { xdr, TransactionBuilder, MuxedAccount } = require('@stellar/stellar-base');

const FORMAT = 2;

function readStdin() {
  return require('fs').readFileSync(0, 'utf8');
}

// "txFeeBumpInnerSuccess" -> "TxFeeBumpInnerSuccess", "pathPaymentStrictSend" -> "PathPaymentStrictSend"
function pascal(name) {
  return name.charAt(0).toUpperCase() + name.slice(1);
}

// Split a G... or M... address into the G... account and the mux id.
function account(address) {
  if (address && address.startsWith('M')) {
    const m = MuxedAccount.fromAddress(address, '0');
    return [m.baseAccount().accountId(), Number(m.id())];
  }
  return [address, null];
}

function envelopes(meta) {
  const v = meta.value();
  if (meta.switch() === 0) {
    return v.txSet().txes();
  }
  const out = [];
  for (const phase of v.txSet().v1TxSet().phases()) {
    if (phase.switch() === 0) {
      for (const component of phase.v0Components()) {
        out.push(...component.txsMaybeDiscountedFee().txes());
      }
    } else {
      for (const stage of phase.parallelTxsComponent().executionStages()) {
        for (const cluster of stage) {
          out.push(...cluster);
        }
      }
    }
  }
  return out;
}

const DESTINATION_OPS = new Set([
  'payment',
  'pathPaymentStrictSend',
  'pathPaymentStrictReceive',
  'accountMerge',
  'createAccount',
]);

function normalizeTx(processing, envelope, passphrase) {
  const pair = processing.result();
  const result = pair.result();
  const code = result.result().switch().name;
  const tx = TransactionBuilder.fromXDR(envelope, passphrase);
  const isFeeBump = tx.innerTransaction !== undefined;
  const inner = isFeeBump ? tx.innerTransaction : tx;

  const [source, sourceMux] = account(inner.source);
  const [feeSource, feeSourceMux] = isFeeBump ? account(tx.feeSource) : [source, sourceMux];

  const operations = inner.operations.map((op, index) => {
    const [opSource, opMux] = account(op.source || inner.source);
    const out = {
      index,
      type: pascal(op.type),
      source: opSource,
      source_mux_id: opMux,
    };
    if (DESTINATION_OPS.has(op.type)) {
      const [dest, destMux] = account(op.destination);
      out.destination = dest;
      out.destination_mux_id = destMux;
    }
    return out;
  });

  const out = {
    hash: pair.transactionHash().toString('hex'),
    inner_hash: isFeeBump ? inner.hash().toString('hex') : null,
    fee_source: feeSource,
    fee_source_mux_id: feeSourceMux,
    source,
    source_mux_id: sourceMux,
    fee_charged: Number(result.feeCharged().toString()),
    successful: code === 'txSuccess' || code === 'txFeeBumpInnerSuccess',
    result: pascal(code),
    operations,
  };
  if (isFeeBump) {
    out.inner_result = pascal(result.result().innerResultPair().result().result().switch().name);
  } else {
    out.inner_result = null;
  }
  // The SDK hashes the envelope itself; the result pair's hash is the ledger's
  // claim. They must agree, or the envelope was matched wrongly.
  if (tx.hash().toString('hex') !== out.hash) {
    throw new Error(`hash mismatch for ${out.hash}`);
  }
  return out;
}

function normalizeLedger(line, passphrase) {
  const meta = xdr.LedgerCloseMeta.fromXDR(line, 'base64');
  const v = meta.value();
  const header = v.ledgerHeader().header();

  const byHash = new Map();
  for (const env of envelopes(meta)) {
    const tx = TransactionBuilder.fromXDR(env, passphrase);
    byHash.set(tx.hash().toString('hex'), env);
  }

  const transactions = v.txProcessing().map((processing) => {
    const hash = processing.result().transactionHash().toString('hex');
    const env = byHash.get(hash);
    if (!env) {
      throw new Error(`transaction ${hash} has no envelope in the ledger's transaction set`);
    }
    return normalizeTx(processing, env, passphrase);
  });

  return {
    sequence: header.ledgerSeq(),
    protocol: header.ledgerVersion(),
    close_time: Number(header.scpValue().closeTime().toString()),
    transactions,
  };
}

function main() {
  const passphrase = process.env.ODDLEDGER_NETWORK_PASSPHRASE;
  if (!passphrase) {
    console.error('error: ODDLEDGER_NETWORK_PASSPHRASE is not set');
    process.exit(2);
  }
  const lines = readStdin()
    .split('\n')
    .map((l) => l.trim())
    .filter((l) => l.length > 0);
  const ledgers = lines.map((l) => normalizeLedger(l, passphrase));
  process.stdout.write(JSON.stringify({ format: FORMAT, ledgers }, null, 2) + '\n');
}

main();
