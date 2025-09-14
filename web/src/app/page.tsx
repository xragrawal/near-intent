import WalletButton from "@/components/WalletButton";
import MarketList from "@/components/MarketList";

export default function Home() {
  return (
    <main className="min-h-screen bg-gradient-to-br from-slate-900 via-purple-900 to-slate-900">
      {/* Netflix-style Header */}
      <header className="sticky top-0 z-50 bg-gradient-to-r from-black/90 to-black/70 backdrop-blur-md border-b border-white/10">
        <div className="mx-auto flex max-w-7xl items-center justify-between px-6 py-4">
          <div className="flex items-center gap-3">
            <div className="flex items-center gap-2">
              <div className="size-10 rounded-lg bg-gradient-to-br from-indigo-500 to-purple-600 flex items-center justify-center">
                <span className="text-white font-bold text-lg">N</span>
              </div>
              <span className="text-xl font-bold bg-gradient-to-r from-white to-gray-300 bg-clip-text text-transparent">
                Near Intent
              </span>
            </div>
            <nav className="hidden md:flex items-center gap-6 ml-8">
              <a href="#" className="text-white hover:text-gray-300 transition-colors">Markets</a>
              <a href="#" className="text-gray-400 hover:text-white transition-colors">Categories</a>
              <a href="#" className="text-gray-400 hover:text-white transition-colors">Trending</a>
              <a href="#" className="text-gray-400 hover:text-white transition-colors">My Positions</a>
            </nav>
          </div>
          <div className="flex items-center gap-4">
            <WalletButton />
          </div>
        </div>
      </header>

      {/* Hero Section - Netflix Style */}
      <section className="relative overflow-hidden">
        <div className="absolute inset-0 bg-gradient-to-r from-black/80 via-black/40 to-transparent z-10"></div>
        <div className="absolute inset-0 bg-gradient-to-t from-black/60 via-transparent to-transparent z-10"></div>
        
        <div className="relative z-20 mx-auto max-w-7xl px-6 py-20">
          <div className="max-w-3xl">
            <h1 className="text-5xl md:text-7xl font-black tracking-tight text-white mb-6 leading-tight">
              Trade the
              <span className="block bg-gradient-to-r from-indigo-400 via-purple-400 to-pink-400 bg-clip-text text-transparent">
                Future
              </span>
            </h1>
            <p className="text-xl text-gray-300 mb-8 leading-relaxed max-w-2xl">
              Predict, trade, and profit from real-world events. The world's most advanced 
              prediction market powered by NEAR Protocol and cross-chain intents.
            </p>
            <div className="flex flex-col sm:flex-row gap-4">
              <a 
                href="/create" 
                className="inline-flex items-center justify-center px-8 py-4 bg-gradient-to-r from-indigo-600 to-purple-600 text-white font-semibold rounded-xl hover:from-indigo-700 hover:to-purple-700 transition-all duration-300 transform hover:scale-105 shadow-2xl"
              >
                Create Market
                <svg className="ml-2 w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M12 6v6m0 0v6m0-6h6m-6 0H6" />
                </svg>
              </a>
              <a 
                href="/trade" 
                className="inline-flex items-center justify-center px-8 py-4 bg-white/10 backdrop-blur-sm text-white font-semibold rounded-xl border border-white/20 hover:bg-white/20 transition-all duration-300"
              >
                Start Trading
                <svg className="ml-2 w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M13 7l5 5m0 0l-5 5m5-5H6" />
                </svg>
              </a>
            </div>
          </div>
        </div>
      </section>

      {/* Market Categories - Netflix Style */}
      <section className="py-16">
        <div className="mx-auto max-w-7xl px-6">
          <div className="flex items-center justify-between mb-8">
            <h2 className="text-3xl font-bold text-white">Trending Markets</h2>
            <div className="flex gap-2">
              <button className="px-4 py-2 bg-white/10 text-white rounded-lg hover:bg-white/20 transition-colors">
                All
              </button>
              <button className="px-4 py-2 text-gray-400 hover:text-white transition-colors">
                Crypto
              </button>
              <button className="px-4 py-2 text-gray-400 hover:text-white transition-colors">
                Politics
              </button>
              <button className="px-4 py-2 text-gray-400 hover:text-white transition-colors">
                Sports
              </button>
            </div>
          </div>
          <MarketList />
        </div>
      </section>

      {/* Additional Sections */}
      <section className="py-16 bg-black/20">
        <div className="mx-auto max-w-7xl px-6">
          <h2 className="text-3xl font-bold text-white mb-8">Featured Categories</h2>
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-6">
            {[
              { title: "Crypto & DeFi", count: "24 markets", color: "from-orange-500 to-red-500" },
              { title: "Politics", count: "18 markets", color: "from-blue-500 to-indigo-500" },
              { title: "Sports", count: "12 markets", color: "from-green-500 to-emerald-500" },
              { title: "Technology", count: "8 markets", color: "from-purple-500 to-pink-500" }
            ].map((category, index) => (
              <div key={index} className="group relative overflow-hidden rounded-2xl bg-gradient-to-br from-gray-800/50 to-gray-900/50 backdrop-blur-sm border border-white/10 hover:border-white/20 transition-all duration-300 cursor-pointer">
                <div className={`absolute inset-0 bg-gradient-to-br ${category.color} opacity-20 group-hover:opacity-30 transition-opacity duration-300`}></div>
                <div className="relative p-6">
                  <h3 className="text-xl font-semibold text-white mb-2">{category.title}</h3>
                  <p className="text-gray-400 text-sm">{category.count}</p>
                </div>
              </div>
            ))}
          </div>
        </div>
      </section>
    </main>
  );
}
