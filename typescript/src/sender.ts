import {
  Connection,
  VersionedTransaction,
} from "@solana/web3.js";

// ============================================================================
// Jito endpoints
// ============================================================================

export const JITO_ENDPOINTS = [
  "https://frankfurt.mainnet.block-engine.jito.wtf/api/v1/bundles",
  "https://amsterdam.mainnet.block-engine.jito.wtf/api/v1/bundles",
  "https://ny.mainnet.block-engine.jito.wtf/api/v1/bundles",
  "https://mainnet.block-engine.jito.wtf/api/v1/bundles",
];

export const JITO_TIP_ACCOUNTS = [
  "96gYZGLnJYVFmbjzopPSU6QiEV5fGqZNyN9nmNhvrZU5",
  "HFqU5x63VTqvQss8hp11i4wVV8bD44PvwucfZ2bU7gRe",
  "Cw8CFyM9FkoMi7K7Crf6HNQqf4uEMzpKw6QNghXLvLkY",
  "ADaUMid9yfUytqMBgopwjb2DTLSokTSzL1zt6iGPaS49",
  "DfXygSm4jCyNCybVYYK6DwvWqjKee8pbDmJGcLWNDXjh",
  "ADuUkR4vqLUMWXxW9gh6D6L8pMSawimctcNZ5pGwDcEt",
  "DttWaMuVvTiduZRnguLF7jNxTgiMBZ1hyAumKUiL2KRL",
  "3AVi9Tg9Uo68tJfuvoKvqKNWKkC5wPdSSdeBnizKZ6jT",
];

// ============================================================================
// Send & Confirm (RPC)
// ============================================================================

export async function sendAndConfirm(
  connection: Connection,
  tx: VersionedTransaction,
  label: string,
  timeoutSec: number = 60,
): Promise<string> {
  const sig = await connection.sendTransaction(tx, { skipPreflight: true });
  console.log(`  ${label}: ${sig.slice(0, 20)}... (polling)`);

  for (let i = 0; i < timeoutSec; i++) {
    await new Promise((r) => setTimeout(r, 1000));
    const status = await connection.getSignatureStatus(sig);
    if (
      status.value?.confirmationStatus === "confirmed" ||
      status.value?.confirmationStatus === "finalized"
    ) {
      if (status.value.err)
        throw new Error(`${label} failed: ${JSON.stringify(status.value.err)}`);
      console.log(`  ${label} confirmed!`);
      return sig;
    }
  }
  throw new Error(`${label} timed out after ${timeoutSec}s`);
}

// ============================================================================
// Jito Bundle Submission
// ============================================================================

export async function submitJitoBundle(
  txs: VersionedTransaction[],
  endpoints: string[] = JITO_ENDPOINTS,
): Promise<{ bundleId: string; endpoint: string }> {
  const bs58 = require("bs58").default;
  const encodedTxs = txs.map((tx) => bs58.encode(tx.serialize()));

  for (const endpoint of endpoints) {
    try {
      console.log(`  Trying ${endpoint.split("//")[1].split(".")[0]}...`);
      const res = await fetch(endpoint, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          jsonrpc: "2.0",
          id: 1,
          method: "sendBundle",
          params: [encodedTxs],
        }),
      });

      const json: any = await res.json();
      if (json.error) {
        console.log(`    Error: ${json.error.message}`);
        continue;
      }
      return { bundleId: json.result, endpoint };
    } catch (e: any) {
      console.log(`    Failed: ${e.message}`);
    }
  }
  throw new Error("All Jito endpoints failed");
}

// ============================================================================
// Jito Bundle Status Polling
// ============================================================================

export async function pollBundleStatus(
  bundleId: string,
  endpoint: string,
  timeoutSec: number = 60,
): Promise<any> {
  console.log(`  Polling bundle ${bundleId.slice(0, 16)}...`);

  for (let i = 0; i < Math.ceil(timeoutSec / 2); i++) {
    await new Promise((r) => setTimeout(r, 2000));

    const res = await fetch(endpoint, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        jsonrpc: "2.0",
        id: 1,
        method: "getBundleStatuses",
        params: [[bundleId]],
      }),
    });

    const json: any = await res.json();
    const statuses = json.result?.value;
    if (statuses && statuses.length > 0) {
      const status = statuses[0];
      console.log(`  Status: ${status.confirmation_status || "processing"} (attempt ${i + 1})`);
      if (
        status.confirmation_status === "confirmed" ||
        status.confirmation_status === "finalized"
      ) {
        return status;
      }
    }
  }
  throw new Error(`Bundle timed out after ${timeoutSec}s`);
}

// ============================================================================
// Parse swap output from simulation logs
// ============================================================================

export function parseSwapOutput(logs: string[]): bigint {
  for (const log of logs) {
    const match = log.match(/Swap complete: input=\d+, output=(\d+)/);
    if (match) return BigInt(match[1]);
  }
  throw new Error("Could not parse swap output from logs");
}
