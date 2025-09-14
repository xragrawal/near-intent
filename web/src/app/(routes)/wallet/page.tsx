"use client";

import { useEffect, useState } from "react";
import { setupWalletSelector, type WalletSelector } from "@near-wallet-selector/core";
import { setupModal } from "@near-wallet-selector/modal-ui";
import { setupMyNearWallet } from "@near-wallet-selector/my-near-wallet";
import { setupHereWallet } from "@near-wallet-selector/here-wallet";
import { setupMeteorWallet } from "@near-wallet-selector/meteor-wallet";
import "@near-wallet-selector/modal-ui/styles.css";
import SmartWalletPanel from "@/components/SmartWalletPanel";
import { nearConfig as config } from "@/lib/config";

export default function WalletPage() {
  const [selector, setSelector] = useState<WalletSelector | null>(null);
  const [accountId, setAccountId] = useState<string | null>(null);

  useEffect(() => {
    async function init() {
      const sel = await setupWalletSelector({
        network: "testnet",
        modules: [
          setupMyNearWallet(),
          setupHereWallet(),
          setupMeteorWallet(),
        ],
      });
      setSelector(sel);
      const state = sel.store.getState();
      const acc = state.accounts.find((a) => a.active);
      setAccountId(acc?.accountId ?? null);
    }
    init();
  }, []);

  async function openModal() {
    if (!selector) return;
    const modal = setupModal(selector, { 
      contractId: 'verifier.ashpk20.testnet', // Use real deployed contract
      methodNames: ['get_markets', 'create_market'] // Real methods from contract
    });
    modal.show();
  }

  async function signOut() {
    if (!selector) return;
    try {
      const state = selector.store.getState();
      const wallet = state.wallet;
      if (wallet) {
        await wallet.signOut();
        setAccountId(null);
      }
    } catch (error) {
      console.error("Failed to sign out:", error);
    }
  }

  return (
    <main className="mx-auto min-h-screen max-w-xl px-6 py-10">
      <h1 className="mb-6 text-2xl font-semibold">Wallet</h1>
      <div className="space-y-6 rounded-xl border border-white/10 bg-white/5 p-6 backdrop-blur">
        {accountId ? (
          <div className="space-y-4">
            <p className="text-sm text-neutral-200">Connected as {accountId}</p>
            <button onClick={signOut} className="rounded-md border border-white/10 px-4 py-2 text-sm font-medium hover:bg-white/10">Disconnect</button>
          </div>
        ) : (
          <button onClick={openModal} className="rounded-md bg-indigo-500/90 px-4 py-2 text-sm font-medium text-white backdrop-blur hover:bg-indigo-400">Connect Wallet</button>
        )}
        <SmartWalletPanel />
      </div>
    </main>
  );
}


