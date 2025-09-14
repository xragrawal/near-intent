"use client";

import { setupWalletSelector, type WalletSelector, type AccountState } from "@near-wallet-selector/core";
import { setupMyNearWallet } from "@near-wallet-selector/my-near-wallet";
import { setupHereWallet } from "@near-wallet-selector/here-wallet";
import { setupMeteorWallet } from "@near-wallet-selector/meteor-wallet";
import { providers } from "near-api-js";
import { nearConfig as config } from "./config";

let selectorPromise: Promise<WalletSelector> | null = null;

export function getSelector(): Promise<WalletSelector> {
  if (!selectorPromise) {
    selectorPromise = setupWalletSelector({
      network: {
        networkId: config.networkId,
        nodeUrl: config.nodeUrl,
        helperUrl: config.helperUrl,
        explorerUrl: config.explorerUrl,
        indexerUrl: config.helperUrl,
      },
      modules: [setupMyNearWallet(), setupHereWallet(), setupMeteorWallet()],
    });
  }
  return selectorPromise;
}

export async function getActiveAccountId(): Promise<string | null> {
  try {
    const sel = await getSelector();
    const state = sel.store.getState();
    const acc = state.accounts.find((a: AccountState) => a.active);
    return acc?.accountId ?? null;
  } catch (error) {
    console.warn("No wallet selected:", error);
    return null;
  }
}

export async function view<T = unknown>({
  contractId,
  method,
  args,
}: {
  contractId: string;
  method: string;
  args: Record<string, unknown>;
}): Promise<T> {
  const provider = new providers.JsonRpcProvider({ url: config.nodeUrl });
  const resUnknown = await (provider as unknown as { query: (args: unknown) => Promise<unknown> }).query({
    request_type: "call_function",
    account_id: contractId,
    method_name: method,
    args_base64: Buffer.from(JSON.stringify(args)).toString("base64"),
    finality: "optimistic",
  });
  const res = resUnknown as { result: number[] };
  return JSON.parse(Buffer.from(res.result).toString()) as T;
}

export async function call({
  contractId,
  method,
  args,
  gas,
  deposit,
}: {
  contractId: string;
  method: string;
  args: Record<string, unknown>;
  gas?: string | number;
  deposit?: string;
}) {
  const sel = await getSelector();
  const state = sel.store.getState();
  
  if (!state.wallet) {
    throw new Error("No wallet selected. Please connect your wallet first.");
  }
  
  const wallet = state.wallet;
  const accountId = await getActiveAccountId();
  
  if (!accountId) {
    throw new Error("No active account found. Please connect your wallet first.");
  }
  
  return wallet.signAndSendTransaction({
    signerId: accountId,
    receiverId: contractId,
    actions: [
      {
        type: "FunctionCall",
        params: {
          methodName: method,
          args,
          gas: (typeof gas === "number" ? String(gas) : gas) ?? "150000000000000",
          deposit: deposit ?? "0",
        },
      },
    ],
  });
}


