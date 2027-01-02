# Futures that are surely worth dollars (LIVE-R7)

His limits are in dollars, and the prop firm's system (ProjectX) doesn't say what a contract is priced in. So Atlas opens a contract only when three things it gets from the broker are those of one contract on this list:
the code in the contract's id, the contract's name, and the dollars per point (tick value over tick size). Everything else is refused; closing always works, and asks.

The list stands in `rust/crates/atlas-rules/src/trade.rs` (`DOLLAR_CONTRACTS`); both apps hold a copy, and both must say yes.

**Looked up on 2027-01-02.** A contract is on the list only when all of this was found:
- **The id and the broker's tick value:** the example answers in ProjectX's own documentation, [available contracts](https://gateway.docs.projectx.com/docs/api-reference/market-data/available-contracts/) and
  [search contracts](https://gateway.docs.projectx.com/docs/api-reference/market-data/search-contracts/).
- **His firm offers it:** [Topstep's list](https://help.topstep.com/en/articles/8284206-when-and-what-products-can-i-trade).
- **What one point is worth, and that it is in dollars:** CME Group's own pages and papers, below. They were read through a search engine's excerpts, because the exchange's site didn't answer this computer; the figures agree with ProjectX's
  tick values in every row. Whoever can open the pages should look once more.

| Name | Code | Dollars per point | Exchange's source |
|---|---|---|---|
| ES, MES, MNQ, M2K | EP, MES, MNQ, M2K | 50, 5, 2, 5 | [Micro E-mini FAQ](https://www.cmegroup.com/articles/faqs/micro-e-mini-equity-index-futures-frequently-asked-questions.html) |
| NQ | ENQ | 20 | [E-mini Nasdaq-100 specs](https://www.cmegroup.com/markets/equities/nasdaq/e-mini-nasdaq-100.contractSpecs.html) |
| RTY | RTY | 50 | [E-mini Russell 2000](https://www.cmegroup.com/education/courses/learn-about-e-mini-russell-2000-futures/introduction-to-e-mini-russell-2000) |
| NKD (the Nikkei in dollars; NIY is the one in yen) | NKD | 5 | [Nikkei fact card](https://www.cmegroup.com/trading/equity-index/files/nikkei-225-futures-and-options-fc.pdf) |
| MBT, MET | MBT, GMET | 0.1, 0.1 | [Micro Bitcoin specs](https://www.cmegroup.com/markets/cryptocurrencies/bitcoin/micro-bitcoin/specs), [Micro Ether fact card](https://www.cmegroup.com/content/dam/cmegroup/markets/cryptocurrencies/files/micro-ether-futures-fact-card.pdf) |
| 6A, 6B, 6C, 6E, 6J, 6M, 6N, 6S | DA6, BP6, CA6, EU6, JY6, MX6, NE6, SF6 | 100,000; 62,500; 100,000; 125,000; 12,500,000; 500,000; 100,000; 125,000 | [FX product guide](https://www.cmegroup.com/trading/fx/files/fx-product-guide-2023-us.pdf), [AUD specs](https://www.cmegroup.com/markets/fx/g10/australian-dollar/specs), [rule filing 22-564](https://www.cmegroup.com/content/dam/cmegroup/market-regulation/rule-filings/2022/12/22-564.pdf) |
| E7 | EEU | 62,500 | [rule filing 17-392](https://www.cmegroup.com/market-regulation/rule-filings/2017/10/17-392.pdf) |
| M6A, M6B, M6E | M6A, M6B, M6E | 10,000; 6,250; 12,500 | [Micro FX](https://www.cmegroup.com/markets/microsuite/fx.html), [Micro EUR/USD specs](https://www.cmegroup.com/markets/fx/g10/e-micro-euro/specs) |
| HE, LE | HE, GLE | 400, 400 (cents a pound, 40,000 pounds) | [Livestock overview](https://www.cmegroup.com/education/courses/introduction-to-agriculture/livestock/the-livestock-overview), [Live Cattle specs](https://www.cmegroup.com/markets/agriculture/livestock/live-cattle.contractSpecs.html) |
| QG | NQG | 2,500 | [Henry Hub fact card](https://www.cmegroup.com/markets/energy/files/micro-henry-hub-natural-gas-fact-card.pdf), [SER-6122](https://www.cmegroup.com/tools-information/lookups/advisories/market-regulation/SER-6122.html) |

**Left out, so refused for now,** though his firm offers them:
- No documented id: CL, MCL, NG, MNG, RB, HO, PL, GC, MGC, SI, SIL, HG, MHG, ZC, ZW, ZS, ZM, ZL, YM, MYM, ZT, ZF, ZN, TN, ZB, UB.
- QM: the id is documented, but the exchange's own figure for it wasn't found.

**How to add one:** the firm's own list of contracts (`/api/Contract/available`, read with his sign-in, only when he says so) gives the id and the tick value of each; the exchange's page gives the dollars per point. Both go in the table above with
the date, and the row into all three lists.
