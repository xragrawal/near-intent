"use client";

import { useState, useEffect } from "react";
import { getSelector, getActiveAccountId } from "@/lib/near";
import { setupModal } from "@near-wallet-selector/modal-ui";
import "@near-wallet-selector/modal-ui/styles.css";

export default function WalletButton() {
  const [accountId, setAccountId] = useState<string | null>(null);
  const [isConnecting, setIsConnecting] = useState(false);
  const [selector, setSelector] = useState<any>(null);

  useEffect(() => {
    // Initialize selector and check if wallet is already connected
    const initSelector = async () => {
      const sel = await getSelector();
      setSelector(sel);
      
      // Check if already connected
      const state = sel.store.getState();
      const acc = state.accounts.find((a: any) => a.active);
      if (acc) {
        setAccountId(acc.accountId);
      }
    };
    
    initSelector();
  }, []);

  const handleConnect = async () => {
    if (isConnecting || !selector) return;
    
    setIsConnecting(true);
    try {
      // Show wallet selection modal with verifier contract
      const modal = setupModal(selector, {
        contractId: 'verifier.ashpk20.testnet', // Use real deployed contract
        methodNames: ['get_markets', 'create_market'] // Real methods from contract
      });
      
      modal.show();
      
      // Listen for wallet selection
      selector.on('wallet', (args: any) => {
        console.log('Wallet selected:', args);
        // Update account ID after wallet selection
        const state = selector.store.getState();
        const acc = state.accounts.find((a: any) => a.active);
        if (acc) {
          setAccountId(acc.accountId);
        }
        setIsConnecting(false);
      });
      
      // Also listen for account changes
      selector.on('accounts', (args: any) => {
        console.log('Accounts changed:', args);
        const state = selector.store.getState();
        const acc = state.accounts.find((a: any) => a.active);
        if (acc) {
          setAccountId(acc.accountId);
        }
        setIsConnecting(false);
      });
      
    } catch (error) {
      console.error("Failed to connect wallet:", error);
      setIsConnecting(false);
    }
  };

  const handleDisconnect = async () => {
    if (!selector) return;
    
    try {
      const state = selector.store.getState();
      const wallet = state.wallet;
      if (wallet) {
        await wallet.signOut();
        setAccountId(null);
      }
    } catch (error) {
      console.error("Failed to disconnect wallet:", error);
    }
  };

  if (accountId) {
    return (
      <div className="flex items-center gap-3">
        <div className="flex items-center gap-2 px-4 py-2 bg-white/10 backdrop-blur-sm rounded-xl border border-white/20">
          <div className="w-2 h-2 bg-green-400 rounded-full animate-pulse"></div>
          <span className="text-sm text-white font-medium">
            {accountId.length > 20 ? `${accountId.slice(0, 6)}...${accountId.slice(-4)}` : accountId}
          </span>
        </div>
        <button
          onClick={handleDisconnect}
          className="px-4 py-2 text-sm font-medium text-gray-300 hover:text-white hover:bg-white/10 rounded-xl transition-all duration-200"
        >
          Disconnect
        </button>
      </div>
    );
  }

  return (
    <button
      onClick={handleConnect}
      disabled={isConnecting}
      className="inline-flex items-center gap-2 px-6 py-3 bg-gradient-to-r from-indigo-600 to-purple-600 text-white font-semibold rounded-xl hover:from-indigo-700 hover:to-purple-700 disabled:opacity-50 disabled:cursor-not-allowed transition-all duration-300 transform hover:scale-105 shadow-lg"
    >
      {isConnecting ? (
        <>
          <div className="w-4 h-4 border-2 border-white/30 border-t-white rounded-full animate-spin"></div>
          Connecting...
        </>
      ) : (
        <>
          <svg className="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z" />
          </svg>
          Connect Wallet
        </>
      )}
    </button>
  );
}
