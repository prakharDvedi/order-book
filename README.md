# Order Book in Rust

A small learning project that implements a price-time-priority limit order book.

## Build and run

Install Rust and the GNU Windows C linker. This project uses the GNU Windows target because the machine used for this first build does not have the MSVC compatibility libraries installed. The local linker path is set in `.cargo/config.toml`.

With Rust and MSYS2 UCRT64 GCC installed, add the target once:

```powershell
rustup target add x86_64-pc-windows-gnu
```

Then, from the project folder:

```powershell
cargo run
cargo test
```

The demo first rests a buy order at 100, then places a sell at 99. They cross, so the sell fills 3 units against the resting buy at price 100; 2 units remain on the bid.

Prices and quantities are unsigned integers. In a real exchange, prices are usually stored as integer ticks (for example, cents) rather than floating-point numbers.

## How the book is organized

- `BTreeMap<price, VecDeque<Order>>` stores each side. The map sorts price levels; the queue preserves arrival order at one price.
- A buy checks the cheapest ask first. A sell checks the highest bid first.
- Orders cross when the incoming buy's limit is at least the best ask, or the incoming sell's limit is at most the best bid.
- A trade executes at the resting order's price. The smaller remaining quantity is traded; any leftover incoming quantity joins its own side of the book.

## Suggested next steps

1. Add a cancel operation (which means keeping an order-ID-to-price index).
2. Add snapshots that list every price level and its total quantity.
3. Add property tests for invariants such as "best bid is below best ask" after matching.
4. Benchmark alternative data structures once the behavior is clear.
