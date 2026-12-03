use order_book::{OrderBook, Side};

fn main() {
    let mut book = OrderBook::new();

    let (bid_id, bid_trades) = book.place_limit_order(Side::Buy, 100, 5).unwrap();
    println!("Placed bid #{bid_id}; trades: {bid_trades:?}");

    let (ask_id, ask_trades) = book.place_limit_order(Side::Sell, 99, 3).unwrap();
    println!("Placed ask #{ask_id}; trades: {ask_trades:?}");
    println!("Best bid: {:?}", book.best_bid());
    println!("Best ask: {:?}", book.best_ask());
    println!(
        "Bid quantity left at 100: {}",
        book.quantity_at(Side::Buy, 100)
    );
}
