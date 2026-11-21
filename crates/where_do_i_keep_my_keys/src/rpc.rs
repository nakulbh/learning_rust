//! Read-only cluster access.
//!
//! An `RPC` node is the API in front of a Solana validator. Wallets call it
//! for balances and to submit transactions. This lab builds a `getBalance`
//! request and parses a response. It does not open a socket. A missing balance
//! stays an error, because "the request failed" is not the same fact as
//! "the account holds zero".

use serde::Deserialize;

use crate::error::Error;
use crate::secret::SolanaAddress;

/// Lamports. 1 `SOL` is `1_000_000_000` lamports. This type does not use floats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Lamports(u64);

impl Lamports {
    /// Wrap a raw lamport count.
    #[must_use]
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Raw lamport count.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// Decimal `SOL` text. 9 digits after the point, no binary float.
    #[must_use]
    pub fn format_sol(self) -> String {
        const SCALE: u64 = 1_000_000_000;
        let whole = self.0 / SCALE;
        let fraction = self.0 % SCALE;
        format!("{whole}.{fraction:09}")
    }
}

/// One token balance on an owner address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenAmount {
    /// Mint address.
    pub mint: SolanaAddress,
    /// Raw amount, before decimals.
    pub amount: u64,
    /// Decimal places the mint uses. `USDC` uses 6. `SOL` uses 9.
    pub decimals: u8,
}

impl TokenAmount {
    /// Format `amount` with `decimals`, without a float.
    ///
    /// # Errors
    ///
    /// Returns [`Error::BadDecimals`] when `decimals` is above 18.
    pub fn format_amount(self) -> Result<String, Error> {
        format_units(self.amount, self.decimals)
    }
}

/// Format an integer amount with a fixed number of decimal places.
///
/// # Errors
///
/// Returns [`Error::BadDecimals`] when `decimals` is above 18.
pub fn format_units(amount: u64, decimals: u8) -> Result<String, Error> {
    if decimals > 18 {
        return Err(Error::BadDecimals);
    }
    if decimals == 0 {
        return Ok(amount.to_string());
    }
    let Some(scale) = 10_u64.checked_pow(u32::from(decimals)) else {
        return Err(Error::BadDecimals);
    };
    let whole = amount / scale;
    let fraction = amount % scale;
    Ok(format!(
        "{whole}.{fraction:0width$}",
        width = usize::from(decimals)
    ))
}

/// JSON-RPC `getBalance` body.
///
/// The method name is the string Solana expects. The Rust function is not
/// named `get_`, because that prefix means something else in Rust.
#[must_use]
pub fn balance_request(address: &SolanaAddress, id: u64) -> String {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "getBalance",
        "params": [address.to_base58()],
    })
    .to_string()
}

/// Read lamports from a `getBalance` response.
///
/// # Errors
///
/// Returns [`Error::BadRpc`] when the body is not JSON, carries an error
/// object, or has no `result.value`.
pub fn parse_balance(body: &str) -> Result<Lamports, Error> {
    let parsed: BalanceBody = serde_json::from_str(body).map_err(|_| Error::BadRpc)?;
    if parsed.error.is_some() {
        return Err(Error::BadRpc);
    }
    let value = parsed.result.ok_or(Error::BadRpc)?.value;
    Ok(Lamports::new(value))
}

/// Read a trimmed token balance.
///
/// Real wallets call `getTokenAccountsByOwner` and decode SPL account data.
/// This fixture is the fields that matter for a display: owner, mint, amount, decimals.
///
/// # Errors
///
/// Returns [`Error::BadToken`] when a field is missing or an address is invalid.
/// Returns [`Error::BadDecimals`] when `decimals` is above 18.
pub fn parse_token_balance(body: &str) -> Result<(SolanaAddress, TokenAmount), Error> {
    let parsed: TokenBody = serde_json::from_str(body).map_err(|_| Error::BadToken)?;
    if parsed.decimals > 18 {
        return Err(Error::BadDecimals);
    }
    let owner = SolanaAddress::from_base58(&parsed.owner).map_err(|_| Error::BadToken)?;
    let mint = SolanaAddress::from_base58(&parsed.mint).map_err(|_| Error::BadToken)?;
    let amount = parsed.amount.parse::<u64>().map_err(|_| Error::BadToken)?;
    Ok((
        owner,
        TokenAmount {
            mint,
            amount,
            decimals: parsed.decimals,
        },
    ))
}

/// One watched account's `SOL` and tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountSnapshot {
    /// Watched address.
    pub address: SolanaAddress,
    /// `SOL` balance in lamports.
    pub sol: Lamports,
    /// Tokens we were given for this owner. Empty is allowed.
    pub tokens: Vec<TokenAmount>,
}

/// Balances for a watch list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portfolio {
    /// One entry per watched address, in watch-list order.
    pub accounts: Vec<AccountSnapshot>,
}

impl Portfolio {
    /// Sum of `SOL` across the watch list.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Overflow`] when the sum does not fit in `u64`.
    pub fn total_sol(&self) -> Result<Lamports, Error> {
        let total = self
            .accounts
            .iter()
            .try_fold(0_u64, |sum, account| sum.checked_add(account.sol.raw()));
        total.map(Lamports::new).ok_or(Error::Overflow)
    }
}

/// Join a watch list to balance rows.
///
/// Every watched address needs a `SOL` row. A missing row is [`Error::MissingBalance`],
/// not zero. Token rows are optional. Token rows for some other owner are ignored.
///
/// # Errors
///
/// Returns [`Error::EmptyWatchlist`] when `watched` is empty.
/// Returns [`Error::MissingBalance`] when a watched address has no `SOL` row.
pub fn build_portfolio(
    watched: &[SolanaAddress],
    sol: &[(SolanaAddress, Lamports)],
    tokens: &[(SolanaAddress, TokenAmount)],
) -> Result<Portfolio, Error> {
    if watched.is_empty() {
        return Err(Error::EmptyWatchlist);
    }
    let mut accounts = Vec::with_capacity(watched.len());
    for address in watched {
        let balance = sol
            .iter()
            .find(|(owner, _)| owner == address)
            .map(|(_, balance)| *balance)
            .ok_or_else(|| Error::MissingBalance {
                address: address.to_string(),
            })?;
        let account_tokens = tokens
            .iter()
            .filter(|(owner, _)| owner == address)
            .map(|(_, token)| *token)
            .collect();
        accounts.push(AccountSnapshot {
            address: *address,
            sol: balance,
            tokens: account_tokens,
        });
    }
    Ok(Portfolio { accounts })
}

#[derive(Deserialize)]
struct BalanceBody {
    result: Option<BalanceResult>,
    error: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct BalanceResult {
    value: u64,
}

#[derive(Deserialize)]
struct TokenBody {
    owner: String,
    mint: String,
    amount: String,
    decimals: u8,
}

#[cfg(test)]
mod tests {
    use super::{
        Lamports, balance_request, build_portfolio, format_units, parse_balance,
        parse_token_balance,
    };
    use crate::secret::SolanaAddress;

    fn address(byte: u8) -> SolanaAddress {
        SolanaAddress::from_verifying_bytes([byte; 32])
    }

    #[test]
    fn task_08_small_rust_lamports_are_not_floats() {
        assert_eq!(Lamports::new(1_500_000_000).format_sol(), "1.500000000");
        assert_eq!(Lamports::new(1).format_sol(), "0.000000001");
        assert_eq!(Lamports::new(0).format_sol(), "0.000000000");
        assert_eq!(format_units(1_500_000, 6).expect("usdc"), "1.500000");
        assert_eq!(format_units(7, 0).expect("zero decimals"), "7");
        assert!(format_units(1, 19).is_err());
    }

    #[test]
    fn task_08_small_solana_balance_request_shape() {
        let slide = "4QnxZ8oZJjBQ6wVydfcWRRXh6jWCzsyB2NDC27q8R75q";
        let address = SolanaAddress::from_base58(slide).expect("class slide address");
        let body = balance_request(&address, 1);
        assert!(body.contains("getBalance"));
        assert!(body.contains(slide));
        assert!(body.contains("\"jsonrpc\":\"2.0\""));
    }

    #[test]
    fn task_08_medium_parse_sol_and_token() {
        let body = r#"{"jsonrpc":"2.0","result":{"context":{"slot":1},"value":1500000000},"id":1}"#;
        let lamports = parse_balance(body).expect("balance");
        assert_eq!(lamports.format_sol(), "1.500000000");
        assert!(parse_balance(r#"{"jsonrpc":"2.0","error":{"code":-32600},"id":1}"#).is_err());

        let owner = address(4);
        let mint = SolanaAddress::from_base58("EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v")
            .expect("usdc mint");
        let token_body =
            format!(r#"{{"owner":"{owner}","mint":"{mint}","amount":"1500000","decimals":6}}"#);
        let (parsed_owner, token) = parse_token_balance(&token_body).expect("token");
        assert_eq!(parsed_owner, owner);
        assert_eq!(token.format_amount().expect("format"), "1.500000");
    }

    #[test]
    fn task_09_medium_missing_rpc_is_not_zero() {
        let watched = address(1);
        let other = address(2);
        let err =
            build_portfolio(&[watched], &[(other, Lamports::new(5))], &[]).expect_err("missing");
        let text = err.to_string();
        assert!(text.contains(&watched.to_base58()));
        assert!(!text.contains("0.000000000"));

        let portfolio = build_portfolio(
            &[watched, other],
            &[
                (watched, Lamports::new(1_000)),
                (other, Lamports::new(2_000)),
            ],
            &[],
        )
        .expect("rows");
        assert_eq!(portfolio.total_sol().expect("sum").raw(), 3_000);
        assert!(build_portfolio(&[], &[], &[]).is_err());
    }
}
