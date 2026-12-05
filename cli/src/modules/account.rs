use kaspa_wallet_core::account::{
    BIP32_ACCOUNT_KIND, BIP32_P2SH_ACCOUNT_KIND, BIP32_P2SH_WATCH_ACCOUNT_KIND, BIP32_WATCH_ACCOUNT_KIND, LEGACY_ACCOUNT_KIND,
    MULTISIG_ACCOUNT_KIND,
};

use crate::imports::*;
use crate::wizards;

fn parse_create_account_kind(kind: Option<&str>) -> Result<AccountKind> {
    match kind {
        Some(kind) => Ok(kind.parse::<AccountKind>()?),
        None => Ok(BIP32_ACCOUNT_KIND.into()),
    }
}

fn parse_watch_account_kind(kind: &str) -> Option<AccountKind> {
    match kind {
        "bip32" => Some(BIP32_WATCH_ACCOUNT_KIND.into()),
        "bip32-p2sh" | "bip32-p2sh-p2pkh" => Some(BIP32_P2SH_WATCH_ACCOUNT_KIND.into()),
        _ => None,
    }
}

#[derive(Default, Handler)]
#[help("Account management operations")]
pub struct Account;

impl Account {
    async fn main(self: Arc<Self>, ctx: &Arc<dyn Context>, mut argv: Vec<String>, _cmd: &str) -> Result<()> {
        let ctx = ctx.clone().downcast_arc::<KaspaCli>()?;
        let wallet = ctx.wallet();

        if !wallet.is_open() {
            return Err(Error::WalletIsNotOpen);
        }

        if argv.is_empty() {
            return self.display_help(ctx, argv).await;
        }

        let action = argv.remove(0);

        match action.as_str() {
            "name" => {
                if argv.len() != 1 {
                    tprintln!(ctx, "usage: 'account name <name>' or 'account name remove'");
                    return Ok(());
                } else {
                    let (wallet_secret, _) = ctx.ask_wallet_secret(None).await?;
                    let _ = ctx.notifier().show(Notification::Processing).await;
                    let account = ctx.select_account().await?;
                    let name = argv.remove(0);
                    if name == "remove" {
                        account.rename(&wallet_secret, None).await?;
                    } else {
                        account.rename(&wallet_secret, Some(name.as_str())).await?;
                    }
                }
            }
            "create" => {
                let account_kind = parse_create_account_kind(argv.first().map(|kind| kind.as_str()))?;
                if !argv.is_empty() {
                    argv.remove(0);
                }

                let account_name = if argv.is_empty() {
                    None
                } else {
                    let name = argv.remove(0);
                    let name = name.trim().to_string();

                    Some(name)
                };

                let prv_key_data_info = ctx.select_private_key().await?;

                let account_name = account_name.as_deref();
                wizards::account::create(&ctx, prv_key_data_info, account_kind, account_name).await?;
            }
            "import" => {
                if argv.is_empty() {
                    tprintln!(ctx, "usage: 'account import <import-type> <key-type> [extra keys]'");
                    tprintln!(ctx, "");
                    tprintln!(ctx, "examples:");
                    tprintln!(ctx, "");
                    ctx.term().help(
                        &[
                            ("account import legacy-data", "Import KDX keydata file or kaspanet web wallet data on the same domain"),
                            (
                                "account import mnemonic bip32",
                                "Import Bip32 (12 or 24 word mnemonics used by kaspawallet, kaspium, onekey, tangem etc.)",
                            ),
                            (
                                "account import mnemonic legacy",
                                "Import accounts 12 word mnemonic used by legacy applications (KDX and kaspanet web wallet)",
                            ),
                            (
                                "account import mnemonic multisig [additional keys]",
                                "Import mnemonic and additional keys for a multisig account",
                            ),
                        ],
                        None,
                    )?;

                    return Ok(());
                }

                let import_kind = argv.remove(0);
                match import_kind.as_ref() {
                    "legacy-data" => {
                        if !argv.is_empty() {
                            tprintln!(ctx, "usage: 'account import legacy-data'");
                            tprintln!(ctx, "too many arguments: {}\r\n", argv.join(" "));
                            return Ok(());
                        }

                        if exists_legacy_v0_keydata().await? {
                            let import_secret = Secret::new(
                                ctx.term()
                                    .ask(true, "Enter the password for the account you are importing: ")
                                    .await?
                                    .trim()
                                    .as_bytes()
                                    .to_vec(),
                            );
                            let wallet_secret =
                                Secret::new(ctx.term().ask(true, "Enter wallet password: ").await?.trim().as_bytes().to_vec());
                            let ctx_ = ctx.clone();
                            wallet
                                .import_legacy_keydata(
                                    &import_secret,
                                    &wallet_secret,
                                    None,
                                    Some(Arc::new(move |processed: usize, _, balance, txid| {
                                        if let Some(txid) = txid {
                                            tprintln!(
                                                ctx_,
                                                "Scan detected {} KAS at index {}; transfer txid: {}",
                                                sompi_to_kaspa_string(balance),
                                                processed,
                                                txid
                                            );
                                        } else if processed > 0 {
                                            tprintln!(
                                                ctx_,
                                                "Scanned {} derivations, found {} KAS",
                                                processed,
                                                sompi_to_kaspa_string(balance)
                                            );
                                        } else {
                                            tprintln!(ctx_, "Please wait... scanning for account UTXOs...");
                                        }
                                    })),
                                )
                                .await?;
                        } else if application_runtime::is_web() {
                            return Err("'kaspanet' web wallet storage not found at this domain name".into());
                        } else {
                            return Err("KDX keydata file not found".into());
                        }
                    }
                    "mnemonic" => {
                        if argv.is_empty() {
                            tprintln!(ctx, "usage: 'account import mnemonic <bip32|bip32-p2sh-p2pkh|legacy|multisig>'");
                            tprintln!(ctx, "please specify the mnemonic type");
                            tprintln!(ctx, "please use 'legacy' for 12-word KDX and kaspanet web wallet mnemonics\r\n");
                            return Ok(());
                        }

                        let account_kind = argv.remove(0);
                        let account_kind = account_kind.parse::<AccountKind>()?;

                        match account_kind.as_ref() {
                            LEGACY_ACCOUNT_KIND | BIP32_ACCOUNT_KIND | BIP32_P2SH_ACCOUNT_KIND => {
                                if !argv.is_empty() {
                                    tprintln!(ctx, "too many arguments: {}\r\n", argv.join(" "));
                                    return Ok(());
                                }
                                crate::wizards::import::import_with_mnemonic(&ctx, account_kind, &argv).await?;
                            }
                            MULTISIG_ACCOUNT_KIND => {
                                crate::wizards::import::import_with_mnemonic(&ctx, account_kind, &argv).await?;
                            }
                            _ => {
                                tprintln!(ctx, "account import is not supported for this account type: '{account_kind}'\r\n");
                                return Ok(());
                            }
                        }

                        return Ok(());
                    }
                    _ => {
                        tprintln!(ctx, "unknown account import type: '{import_kind}'");
                        tprintln!(ctx, "supported import types are: 'mnemonic', 'legacy-data' or 'multisig-watch'\r\n");
                        return Ok(());
                    }
                }
            }
            "watch" => {
                if argv.is_empty() {
                    tprintln!(ctx, "usage: 'account watch <watch-type> [account name]'");
                    tprintln!(ctx, "");
                    tprintln!(ctx, "examples:");
                    tprintln!(ctx, "");
                    ctx.term().help(
                        &[
                            ("account watch bip32", "Import a extended public key for a watch-only bip32 account"),
                            (
                                "account watch bip32-p2sh-p2pkh [name]",
                                "Import an extended public key for a watch-only KIP-22 P2SH-P2PKH account",
                            ),
                            ("account watch multisig", "Import extended public keys for a watch-only multisig account"),
                        ],
                        None,
                    )?;

                    return Ok(());
                }

                let watch_kind = argv.remove(0);

                let account_name = argv.first().map(|name| name.trim()).filter(|name| !name.is_empty()).map(|name| name.to_string());

                let account_name = account_name.as_deref();

                match watch_kind.as_ref() {
                    "bip32" | "bip32-p2sh" | "bip32-p2sh-p2pkh" => {
                        let account_kind = parse_watch_account_kind(&watch_kind).expect("matched watch account kind");
                        wizards::account::bip32_watch(&ctx, account_name, account_kind).await?;
                    }
                    "multisig" => {
                        wizards::account::multisig_watch(&ctx, account_name).await?;
                    }
                    _ => {
                        tprintln!(ctx, "unknown account watch type: '{watch_kind}'");
                        tprintln!(ctx, "supported watch types are: 'bip32', 'bip32-p2sh-p2pkh' or 'multisig'\r\n");
                        return Ok(());
                    }
                }
            }
            "scan" | "sweep" => {
                let len = argv.len();
                let mut start = 0;
                let mut count = 100_000;
                let window = 128;
                if len >= 2 {
                    start = argv.remove(0).parse::<usize>()?;
                    count = argv.remove(0).parse::<usize>()?;
                } else if len == 1 {
                    count = argv.remove(0).parse::<usize>()?;
                }

                count = count.max(1);

                let sweep = action.eq("sweep");
                // TODO fee_rate
                let fee_rate = None;
                self.derivation_scan(&ctx, start, count, window, sweep, fee_rate).await?;
            }
            v => {
                tprintln!(ctx, "unknown command: '{v}'\r\n");
                return self.display_help(ctx, argv).await;
            }
        }

        Ok(())
    }

    async fn display_help(self: Arc<Self>, ctx: Arc<KaspaCli>, _argv: Vec<String>) -> Result<()> {
        ctx.term().help(
            &[
                (
                    "create [<type>] [<name>]",
                    "Create a new account (types: 'bip32' (default), 'bip32-p2sh-p2pkh' (KIP-22), 'legacy', 'multisig')",
                ),
                (
                    "import <import-type> [<key-type> [extra keys]]",
                    "Import accounts from a private key using 24 or 12 word mnemonic or legacy data \
                (KDX and kaspanet web wallet). Use 'account import' for additional help.",
                ),
                ("name <name>", "Name or rename the selected account (use 'remove' to remove the name"),
                ("scan [<derivations>] or scan [<start>] [<derivations>]", "Scan extended address derivation chain (legacy accounts)"),
                (
                    "sweep [<derivations>] or sweep [<start>] [<derivations>]",
                    "Sweep extended address derivation chain (legacy accounts)",
                ),
                // ("purge", "Purge an account from the wallet"),
            ],
            None,
        )?;

        Ok(())
    }

    async fn derivation_scan(
        self: &Arc<Self>,
        ctx: &Arc<KaspaCli>,
        start: usize,
        count: usize,
        window: usize,
        sweep: bool,
        fee_rate: Option<f64>,
    ) -> Result<()> {
        let account = ctx.account().await?;
        let (wallet_secret, payment_secret) = ctx.ask_wallet_secret(Some(&account)).await?;
        let _ = ctx.notifier().show(Notification::Processing).await;
        let abortable = Abortable::new();
        let ctx_ = ctx.clone();

        let account = account.as_derivation_capable()?;

        account
            .derivation_scan(
                wallet_secret,
                payment_secret,
                start,
                start + count,
                window,
                sweep,
                fee_rate,
                &abortable,
                true,
                Some(Arc::new(move |processed: usize, _, balance, txid| {
                    if let Some(txid) = txid {
                        tprintln!(
                            ctx_,
                            "Scan detected {} KAS at index {}; transfer txid: {}",
                            sompi_to_kaspa_string(balance),
                            processed,
                            txid
                        );
                    } else {
                        tprintln!(ctx_, "Scanned {} derivations, found {} KAS", processed, sompi_to_kaspa_string(balance));
                    }
                })),
            )
            .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_create_defaults_to_bip32_p2pk() {
        assert_eq!(parse_create_account_kind(None).unwrap().as_ref(), BIP32_ACCOUNT_KIND);
    }

    #[test]
    fn account_create_accepts_kip22_p2sh_type() {
        assert_eq!(parse_create_account_kind(Some("bip32-p2sh-p2pkh")).unwrap().as_ref(), BIP32_P2SH_ACCOUNT_KIND);
        assert_eq!(parse_create_account_kind(Some("bip32-p2sh")).unwrap().as_ref(), BIP32_P2SH_ACCOUNT_KIND);
    }

    #[test]
    fn account_watch_selects_matching_script_type() {
        assert_eq!(parse_watch_account_kind("bip32").unwrap().as_ref(), BIP32_WATCH_ACCOUNT_KIND);
        assert_eq!(parse_watch_account_kind("bip32-p2sh-p2pkh").unwrap().as_ref(), BIP32_P2SH_WATCH_ACCOUNT_KIND);
        assert_eq!(parse_watch_account_kind("bip32-p2sh").unwrap().as_ref(), BIP32_P2SH_WATCH_ACCOUNT_KIND);
        assert!(parse_watch_account_kind("multisig").is_none());
    }
}
